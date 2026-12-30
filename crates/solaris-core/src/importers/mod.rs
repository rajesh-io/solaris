use crate::collections::atomic_write;
use crate::error::{SolarisError, SolarisResult};
use crate::models::{
    AuthConfig, CURRENT_FORMAT_VERSION, CollectionFile, EnvironmentFile, FormField, HeaderEntry,
    ImportReport, InfoBlock, QueryParam, RequestBody, RequestDefinition, RequestFile,
    RequestSettings, VariableEntry,
};
use crate::security::slugify_filename;
use crate::yaml::{starter_collection_yaml, to_yaml_string, yaml_to_json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Parse a cURL command string into a SOLARIS `RequestFile` (with warnings for unsupported flags).
pub fn parse_curl(curl_cmd: &str) -> SolarisResult<(RequestFile, Vec<String>)> {
    let normalized = curl_cmd
        .replace("\\\r\n", " ")
        .replace("\\\n", " ")
        .replace(['\r', '\n'], " ");
    let tokens = shell_split(&normalized)?;
    if tokens.is_empty() {
        return Err(SolarisError::Import("Empty cURL command".into()));
    }

    let mut method: Option<String> = None;
    let mut url = String::new();
    let mut headers = Vec::new();
    let mut body_parts = Vec::new();
    let mut form_fields = Vec::new();
    let mut multipart_fields = Vec::new();
    let mut auth = AuthConfig::None;
    let mut warnings = Vec::new();

    let mut i = 0;
    if tokens[0].eq_ignore_ascii_case("curl") {
        i = 1;
    }

    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.as_str() {
            "-X" | "--request" => {
                if let Some(m) = tokens.get(i + 1) {
                    method = Some(m.to_ascii_uppercase());
                    i += 2;
                    continue;
                }
            }
            "-H" | "--header" => {
                if let Some(h) = tokens.get(i + 1) {
                    if let Some((k, v)) = h.split_once(':') {
                        headers.push(HeaderEntry {
                            key: k.trim().to_string(),
                            value: v.trim().to_string(),
                            enabled: true,
                            description: None,
                        });
                    }
                    i += 2;
                    continue;
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-ascii" => {
                if let Some(d) = tokens.get(i + 1) {
                    body_parts.push(d.clone());
                    i += 2;
                    continue;
                }
            }
            "--data-urlencode" => {
                if let Some(d) = tokens.get(i + 1) {
                    if let Some((k, v)) = d.split_once('=') {
                        form_fields.push(FormField {
                            key: k.to_string(),
                            value: v.to_string(),
                            field_type: "text".into(),
                            enabled: true,
                            content_type: None,
                        });
                    }
                    i += 2;
                    continue;
                }
            }
            "-F" | "--form" => {
                if let Some(f) = tokens.get(i + 1) {
                    if let Some((k, v)) = f.split_once('=') {
                        let (ft, val) = if let Some(p) = v.strip_prefix('@') {
                            ("file".into(), p.to_string())
                        } else {
                            ("text".into(), v.to_string())
                        };
                        multipart_fields.push(FormField {
                            key: k.to_string(),
                            value: val,
                            field_type: ft,
                            enabled: true,
                            content_type: None,
                        });
                    }
                    i += 2;
                    continue;
                }
            }
            "-u" | "--user" => {
                if let Some(creds) = tokens.get(i + 1) {
                    let (u, p) = creds.split_once(':').unwrap_or((creds.as_str(), ""));
                    auth = AuthConfig::Basic {
                        username: u.to_string(),
                        password: p.to_string(),
                    };
                    i += 2;
                    continue;
                }
            }
            "--url" => {
                if let Some(u) = tokens.get(i + 1) {
                    url = u.clone();
                    i += 2;
                    continue;
                }
            }
            "-k" | "--insecure" => {
                warnings.push("Flag -k/--insecure detected; TLS verification remains ON by default in SOLARIS.".into());
            }
            "--compressed" | "-L" | "--location" | "-s" | "--silent" | "-v" | "--verbose"
            | "-i" => {}
            other if other.starts_with('-') => {
                warnings.push(format!("Ignored unsupported cURL flag: {other}"));
            }
            other => {
                if url.is_empty() {
                    url = other.to_string();
                }
            }
        }
        i += 1;
    }

    if url.is_empty() {
        return Err(SolarisError::Import("No URL found in cURL command".into()));
    }

    let body = if !multipart_fields.is_empty() {
        RequestBody::Multipart {
            fields: multipart_fields,
        }
    } else if !form_fields.is_empty() {
        RequestBody::FormUrlencoded {
            fields: form_fields,
        }
    } else if !body_parts.is_empty() {
        let joined = body_parts.join("&");
        let is_json = headers
            .iter()
            .any(|h| h.key.eq_ignore_ascii_case("content-type") && h.value.contains("json"))
            || joined.trim_start().starts_with('{')
            || joined.trim_start().starts_with('[');
        if is_json {
            RequestBody::Json { content: joined }
        } else {
            RequestBody::Raw {
                content: joined,
                content_type: None,
            }
        }
    } else {
        RequestBody::None
    };

    let resolved_method = method.unwrap_or_else(|| {
        if matches!(body, RequestBody::None) {
            "GET".into()
        } else {
            "POST".into()
        }
    });

    // Extract query params from URL
    let (clean_url, query) = split_query_params(&url);
    let name = format!(
        "{} {}",
        resolved_method,
        clean_url.split('/').next_back().unwrap_or("request")
    );

    let req = RequestFile {
        format_version: CURRENT_FORMAT_VERSION.into(),
        info: InfoBlock {
            name,
            description: Some("Imported from cURL".into()),
            version: None,
            tags: vec!["imported".into()],
        },
        request: RequestDefinition {
            method: resolved_method,
            url: clean_url,
            headers,
            query,
            auth,
            body,
        },
        settings: None,
        variables: BTreeMap::new(),
        scripts: None,
        tests: Vec::new(),
        examples: Vec::new(),
    };

    Ok((req, warnings))
}

/// Import a Postman Collection v2.1 JSON into a native YAML-first SOLARIS collection directory.
pub fn import_postman_collection(
    json_text: &str,
    output_parent: &Path,
) -> SolarisResult<ImportReport> {
    let root: serde_json::Value = serde_json::from_str(json_text)
        .map_err(|e| SolarisError::Import(format!("Invalid Postman JSON: {e}")))?;

    let col_name = root
        .get("info")
        .and_then(|i| i.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or("Imported Postman Collection")
        .to_string();
    let col_desc = root
        .get("info")
        .and_then(|i| i.get("description"))
        .and_then(|d| d.as_str())
        .unwrap_or("")
        .to_string();

    let col_dir = output_parent.join(slugify_filename(&col_name));
    fs::create_dir_all(col_dir.join("folders"))?;
    fs::create_dir_all(col_dir.join("environments"))?;

    let mut variables = BTreeMap::new();
    let mut warnings = Vec::new();
    if let Some(vars) = root.get("variable").and_then(|v| v.as_array()) {
        for v in vars {
            if let Some(k) = v.get("key").and_then(|s| s.as_str()) {
                let is_secret = v.get("type").and_then(|t| t.as_str()) == Some("secret");
                let val = v.get("value").and_then(|s| s.as_str()).map(String::from);
                if is_secret && val.as_deref().map(|s| !s.is_empty()).unwrap_or(false) {
                    warnings.push(format!(
                        "Secret variable '{k}' value was NOT written to YAML for security."
                    ));
                }
                variables.insert(
                    k.to_string(),
                    VariableEntry {
                        value: if is_secret { None } else { val },
                        secret: is_secret,
                        enabled: !v.get("disabled").and_then(|b| b.as_bool()).unwrap_or(false),
                        description: None,
                    },
                );
            }
        }
    }

    let col_file = CollectionFile {
        format_version: CURRENT_FORMAT_VERSION.into(),
        info: InfoBlock {
            name: col_name.clone(),
            description: if col_desc.is_empty() {
                None
            } else {
                Some(col_desc)
            },
            version: Some("1.0.0".into()),
            tags: vec!["postman-import".into()],
        },
        settings: RequestSettings::default(),
        variables,
        auth: parse_postman_auth(root.get("auth"), &mut warnings),
        headers: Vec::new(),
        scripts: None,
        tests: Vec::new(),
        environments: Vec::new(),
        folders: Vec::new(),
    };
    atomic_write(
        &col_dir.join("collection.yaml"),
        &to_yaml_string(&col_file)?,
    )?;

    let mut req_count = 0usize;
    let mut folder_count = 0usize;
    if let Some(items) = root.get("item").and_then(|i| i.as_array()) {
        import_postman_items(
            items,
            &col_dir.join("folders"),
            &mut req_count,
            &mut folder_count,
            &mut warnings,
        )?;
    }

    Ok(ImportReport {
        format: "Postman v2.1".into(),
        collection_name: col_name,
        requests_imported: req_count,
        folders_created: folder_count,
        environments_imported: 0,
        warnings,
        output_path: col_dir.display().to_string(),
    })
}

fn import_postman_items(
    items: &[serde_json::Value],
    dir: &Path,
    req_count: &mut usize,
    folder_count: &mut usize,
    warnings: &mut Vec<String>,
) -> SolarisResult<()> {
    for item in items {
        let name = item
            .get("name")
            .and_then(|n| n.as_str())
            .unwrap_or("Untitled")
            .to_string();
        if let Some(children) = item.get("item").and_then(|c| c.as_array()) {
            let sub = dir.join(slugify_filename(&name));
            fs::create_dir_all(&sub)?;
            *folder_count += 1;
            import_postman_items(children, &sub, req_count, folder_count, warnings)?;
        } else if let Some(req_obj) = item.get("request") {
            let method = req_obj
                .get("method")
                .and_then(|m| m.as_str())
                .unwrap_or("GET")
                .to_ascii_uppercase();
            let raw_url = match req_obj.get("url") {
                Some(serde_json::Value::String(s)) => s.clone(),
                Some(u) => u
                    .get("raw")
                    .and_then(|r| r.as_str())
                    .unwrap_or("")
                    .to_string(),
                None => String::new(),
            };
            let headers = req_obj
                .get("header")
                .and_then(|h| h.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|h| {
                            let k = h.get("key")?.as_str()?;
                            let v = h.get("value").and_then(|v| v.as_str()).unwrap_or("");
                            Some(HeaderEntry {
                                key: k.to_string(),
                                value: v.to_string(),
                                enabled: !h
                                    .get("disabled")
                                    .and_then(|b| b.as_bool())
                                    .unwrap_or(false),
                                description: None,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            let (clean_url, query) = split_query_params(&raw_url);
            let body = parse_postman_body(req_obj.get("body"));
            let auth =
                parse_postman_auth(req_obj.get("auth"), warnings).unwrap_or(AuthConfig::Inherit);

            let rf = RequestFile {
                format_version: CURRENT_FORMAT_VERSION.into(),
                info: InfoBlock {
                    name: name.clone(),
                    description: req_obj
                        .get("description")
                        .and_then(|d| d.as_str())
                        .map(String::from),
                    version: None,
                    tags: Vec::new(),
                },
                request: RequestDefinition {
                    method,
                    url: clean_url,
                    headers,
                    query,
                    auth,
                    body,
                },
                settings: None,
                variables: BTreeMap::new(),
                scripts: None,
                tests: Vec::new(),
                examples: Vec::new(),
            };
            let fname = format!("{}.yaml", slugify_filename(&name));
            atomic_write(&dir.join(fname), &to_yaml_string(&rf)?)?;
            *req_count += 1;
        }
    }
    Ok(())
}

fn parse_postman_body(body: Option<&serde_json::Value>) -> RequestBody {
    let Some(b) = body else {
        return RequestBody::None;
    };
    match b.get("mode").and_then(|m| m.as_str()) {
        Some("raw") => {
            let content = b
                .get("raw")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            let lang = b
                .get("options")
                .and_then(|o| o.get("raw"))
                .and_then(|r| r.get("language"))
                .and_then(|l| l.as_str());
            match lang {
                Some("json") => RequestBody::Json { content },
                Some("xml") => RequestBody::Xml { content },
                Some("html") => RequestBody::Html { content },
                Some("javascript") => RequestBody::Javascript { content },
                _ => RequestBody::Raw {
                    content,
                    content_type: None,
                },
            }
        }
        Some("urlencoded") => {
            let fields = b
                .get("urlencoded")
                .and_then(|a| a.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|f| {
                            Some(FormField {
                                key: f.get("key")?.as_str()?.to_string(),
                                value: f.get("value").and_then(|v| v.as_str()).unwrap_or("").into(),
                                field_type: "text".into(),
                                enabled: !f
                                    .get("disabled")
                                    .and_then(|d| d.as_bool())
                                    .unwrap_or(false),
                                content_type: None,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            RequestBody::FormUrlencoded { fields }
        }
        Some("graphql") => {
            let g = b.get("graphql");
            RequestBody::Graphql {
                query: g
                    .and_then(|o| o.get("query"))
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .into(),
                variables: g
                    .and_then(|o| o.get("variables"))
                    .and_then(|s| s.as_str())
                    .map(String::from),
                operation_name: None,
            }
        }
        _ => RequestBody::None,
    }
}

fn parse_postman_auth(
    auth: Option<&serde_json::Value>,
    warnings: &mut Vec<String>,
) -> Option<AuthConfig> {
    let a = auth?;
    match a.get("type").and_then(|t| t.as_str()) {
        Some("noauth") => Some(AuthConfig::None),
        Some("bearer") => {
            let token = postman_kv(a.get("bearer"), "token").unwrap_or_default();
            Some(AuthConfig::Bearer {
                token,
                prefix: "Bearer".into(),
            })
        }
        Some("basic") => Some(AuthConfig::Basic {
            username: postman_kv(a.get("basic"), "username").unwrap_or_default(),
            password: postman_kv(a.get("basic"), "password").unwrap_or_default(),
        }),
        Some("apikey") => Some(AuthConfig::ApiKey {
            key: postman_kv(a.get("apikey"), "key").unwrap_or_default(),
            value: postman_kv(a.get("apikey"), "value").unwrap_or_default(),
            add_to: postman_kv(a.get("apikey"), "in").unwrap_or_else(|| "header".into()),
        }),
        Some(other) => {
            warnings.push(format!(
                "Postman auth type '{other}' imported as none; review manually."
            ));
            None
        }
        None => None,
    }
}

fn postman_kv(arr: Option<&serde_json::Value>, key: &str) -> Option<String> {
    arr?.as_array()?
        .iter()
        .find(|e| e.get("key").and_then(|k| k.as_str()) == Some(key))?
        .get("value")?
        .as_str()
        .map(String::from)
}

/// Import a Postman Environment JSON into a SOLARIS environment YAML file.
pub fn import_postman_environment(
    json_text: &str,
    collection_root: &Path,
) -> SolarisResult<ImportReport> {
    let root: serde_json::Value = serde_json::from_str(json_text)
        .map_err(|e| SolarisError::Import(format!("Invalid Postman environment JSON: {e}")))?;
    let name = root
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or("imported-env")
        .to_string();
    let mut variables = BTreeMap::new();
    let mut warnings = Vec::new();
    if let Some(vals) = root.get("values").and_then(|v| v.as_array()) {
        for v in vals {
            if let Some(k) = v.get("key").and_then(|s| s.as_str()) {
                let is_secret = v.get("type").and_then(|t| t.as_str()) == Some("secret");
                let val = v.get("value").and_then(|s| s.as_str()).map(String::from);
                if is_secret && val.as_deref().map(|s| !s.is_empty()).unwrap_or(false) {
                    warnings.push(format!(
                        "Secret '{k}' value omitted from YAML; re-enter in OS secure storage."
                    ));
                }
                variables.insert(
                    k.to_string(),
                    VariableEntry {
                        value: if is_secret { None } else { val },
                        secret: is_secret,
                        enabled: v.get("enabled").and_then(|b| b.as_bool()).unwrap_or(true),
                        description: None,
                    },
                );
            }
        }
    }
    let env = EnvironmentFile {
        format_version: CURRENT_FORMAT_VERSION.into(),
        name: name.clone(),
        description: Some("Imported from Postman Environment".into()),
        variables,
    };
    let out_path = collection_root
        .join("environments")
        .join(format!("{}.yaml", slugify_filename(&name)));
    atomic_write(&out_path, &to_yaml_string(&env)?)?;
    Ok(ImportReport {
        format: "Postman Environment".into(),
        collection_name: name,
        requests_imported: 0,
        folders_created: 0,
        environments_imported: 1,
        warnings,
        output_path: out_path.display().to_string(),
    })
}

/// Import an OpenAPI 3.x or Swagger 2.0 spec (JSON or YAML) into a native SOLARIS collection.
pub fn import_openapi(spec_text: &str, output_parent: &Path) -> SolarisResult<ImportReport> {
    let doc: serde_json::Value = serde_json::from_str(spec_text)
        .or_else(|_| yaml_to_json(spec_text))
        .map_err(|e| SolarisError::Import(format!("Invalid OpenAPI JSON/YAML: {e}")))?;

    let is_swagger2 = doc
        .get("swagger")
        .and_then(|v| v.as_str())
        .map(|s| s.starts_with('2'))
        .unwrap_or(false);
    let title = doc
        .get("info")
        .and_then(|i| i.get("title"))
        .and_then(|t| t.as_str())
        .unwrap_or("Imported OpenAPI")
        .to_string();
    let desc = doc
        .get("info")
        .and_then(|i| i.get("description"))
        .and_then(|d| d.as_str())
        .unwrap_or("")
        .to_string();
    let version = doc
        .get("info")
        .and_then(|i| i.get("version"))
        .and_then(|v| v.as_str())
        .unwrap_or("1.0.0")
        .to_string();

    let base_url = if is_swagger2 {
        let host = doc
            .get("host")
            .and_then(|v| v.as_str())
            .unwrap_or("localhost:8080");
        let base_path = doc.get("basePath").and_then(|v| v.as_str()).unwrap_or("");
        let scheme = doc
            .get("schemes")
            .and_then(|s| s.as_array())
            .and_then(|a| a.first())
            .and_then(|s| s.as_str())
            .unwrap_or("https");
        format!("{scheme}://{host}{base_path}")
    } else {
        doc.get("servers")
            .and_then(|s| s.as_array())
            .and_then(|a| a.first())
            .and_then(|s| s.get("url"))
            .and_then(|u| u.as_str())
            .unwrap_or("https://api.example.com")
            .to_string()
    };

    let col_dir = output_parent.join(slugify_filename(&title));
    fs::create_dir_all(col_dir.join("folders"))?;
    fs::create_dir_all(col_dir.join("environments"))?;

    let mut variables = BTreeMap::new();
    variables.insert(
        "base_url".into(),
        VariableEntry {
            value: Some(base_url.trim_end_matches('/').to_string()),
            secret: false,
            enabled: true,
            description: Some("Imported server base URL".into()),
        },
    );

    let col_file = CollectionFile {
        format_version: CURRENT_FORMAT_VERSION.into(),
        info: InfoBlock {
            name: title.clone(),
            description: if desc.is_empty() { None } else { Some(desc) },
            version: Some(version),
            tags: vec!["openapi-import".into()],
        },
        settings: RequestSettings::default(),
        variables,
        auth: None,
        headers: Vec::new(),
        scripts: None,
        tests: Vec::new(),
        environments: Vec::new(),
        folders: Vec::new(),
    };
    atomic_write(
        &col_dir.join("collection.yaml"),
        &to_yaml_string(&col_file)?,
    )?;

    let mut req_count = 0usize;
    let mut folder_count = 0usize;
    let mut created_folders = std::collections::BTreeSet::new();
    let warnings = Vec::new();

    if let Some(paths) = doc.get("paths").and_then(|p| p.as_object()) {
        for (path_key, path_item) in paths {
            let Some(methods) = path_item.as_object() else {
                continue;
            };
            for method in ["get", "post", "put", "patch", "delete", "head", "options"] {
                let Some(op) = methods.get(method) else {
                    continue;
                };
                let op_name = op
                    .get("summary")
                    .or_else(|| op.get("operationId"))
                    .and_then(|s| s.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| format!("{} {}", method.to_ascii_uppercase(), path_key));
                let tag = op
                    .get("tags")
                    .and_then(|t| t.as_array())
                    .and_then(|a| a.first())
                    .and_then(|t| t.as_str())
                    .unwrap_or("general");
                let folder_slug = slugify_filename(tag);
                let folder_path = col_dir.join("folders").join(&folder_slug);
                if created_folders.insert(folder_slug) {
                    fs::create_dir_all(&folder_path)?;
                    folder_count += 1;
                }

                let mut query = Vec::new();
                if let Some(params) = op.get("parameters").and_then(|p| p.as_array()) {
                    for p in params {
                        if p.get("in").and_then(|i| i.as_str()) == Some("query")
                            && let Some(pname) = p.get("name").and_then(|n| n.as_str())
                        {
                            query.push(QueryParam {
                                key: pname.to_string(),
                                value: String::new(),
                                enabled: p
                                    .get("required")
                                    .and_then(|b| b.as_bool())
                                    .unwrap_or(false),
                                description: p
                                    .get("description")
                                    .and_then(|d| d.as_str())
                                    .map(String::from),
                            });
                        }
                    }
                }

                let rf = RequestFile {
                    format_version: CURRENT_FORMAT_VERSION.into(),
                    info: InfoBlock {
                        name: op_name.clone(),
                        description: op
                            .get("description")
                            .and_then(|d| d.as_str())
                            .map(String::from),
                        version: None,
                        tags: vec![tag.to_string()],
                    },
                    request: RequestDefinition {
                        method: method.to_ascii_uppercase(),
                        url: format!("{{{{base_url}}}}{path_key}"),
                        headers: Vec::new(),
                        query,
                        auth: AuthConfig::Inherit,
                        body: if matches!(method, "post" | "put" | "patch") {
                            RequestBody::Json {
                                content: "{}".into(),
                            }
                        } else {
                            RequestBody::None
                        },
                    },
                    settings: None,
                    variables: BTreeMap::new(),
                    scripts: None,
                    tests: Vec::new(),
                    examples: Vec::new(),
                };
                let fname = format!("{}-{}.yaml", method, slugify_filename(&op_name));
                atomic_write(&folder_path.join(fname), &to_yaml_string(&rf)?)?;
                req_count += 1;
            }
        }
    }

    Ok(ImportReport {
        format: if is_swagger2 {
            "Swagger 2.0".into()
        } else {
            "OpenAPI 3.x".into()
        },
        collection_name: title,
        requests_imported: req_count,
        folders_created: folder_count,
        environments_imported: 0,
        warnings,
        output_path: col_dir.display().to_string(),
    })
}

/// Import a basic Bruno `.bru` collection directory into SOLARIS native YAML.
pub fn import_bruno_collection(
    bruno_dir: &Path,
    output_parent: &Path,
) -> SolarisResult<ImportReport> {
    if !bruno_dir.is_dir() {
        return Err(SolarisError::Import(
            "Bruno path must be a directory".into(),
        ));
    }
    let name = bruno_dir
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let col_dir = output_parent.join(format!("{}-solaris", slugify_filename(&name)));
    fs::create_dir_all(col_dir.join("folders"))?;
    atomic_write(
        &col_dir.join("collection.yaml"),
        &starter_collection_yaml(&name, "Imported from Bruno (.bru)"),
    )?;

    let mut req_count = 0usize;
    let mut warnings = Vec::new();
    walk_bru_files(
        bruno_dir,
        &col_dir.join("folders"),
        &mut req_count,
        &mut warnings,
    )?;

    Ok(ImportReport {
        format: "Bruno (.bru)".into(),
        collection_name: name,
        requests_imported: req_count,
        folders_created: 1,
        environments_imported: 0,
        warnings,
        output_path: col_dir.display().to_string(),
    })
}

fn walk_bru_files(
    src: &Path,
    dst: &Path,
    req_count: &mut usize,
    warnings: &mut Vec<String>,
) -> SolarisResult<()> {
    for entry in fs::read_dir(src)?.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let sub = dst.join(slugify_filename(&entry.file_name().to_string_lossy()));
            fs::create_dir_all(&sub)?;
            walk_bru_files(&p, &sub, req_count, warnings)?;
        } else if p.extension().and_then(|e| e.to_str()) == Some("bru") {
            let text = fs::read_to_string(&p)?;
            if let Some(rf) = parse_bru_file(
                &text,
                p.file_stem().and_then(|s| s.to_str()).unwrap_or("request"),
            ) {
                let fname = format!("{}.yaml", slugify_filename(&rf.info.name));
                atomic_write(&dst.join(fname), &to_yaml_string(&rf)?)?;
                *req_count += 1;
            } else {
                warnings.push(format!("Skipped non-request Bruno file: {}", p.display()));
            }
        }
    }
    Ok(())
}

fn parse_bru_file(content: &str, fallback_name: &str) -> Option<RequestFile> {
    let mut name = fallback_name.to_string();
    let mut method = String::new();
    let mut url = String::new();
    let mut section = String::new();
    let mut headers = Vec::new();
    let mut json_body = String::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == "}" {
            section.clear();
            continue;
        }
        if trimmed.ends_with('{') {
            section = trimmed.trim_end_matches('{').trim().to_ascii_lowercase();
            if matches!(
                section.as_str(),
                "get" | "post" | "put" | "patch" | "delete" | "head" | "options"
            ) {
                method = section.to_ascii_uppercase();
            }
            continue;
        }
        if section == "meta" {
            if let Some(v) = trimmed.strip_prefix("name:") {
                name = v.trim().to_string();
            }
        } else if matches!(
            section.as_str(),
            "get" | "post" | "put" | "patch" | "delete" | "head" | "options"
        ) {
            if let Some(v) = trimmed.strip_prefix("url:") {
                url = v.trim().to_string();
            }
        } else if section == "headers" {
            if let Some((k, v)) = trimmed.split_once(':') {
                let enabled = !k.trim().starts_with('~');
                headers.push(HeaderEntry {
                    key: k.trim().trim_start_matches('~').to_string(),
                    value: v.trim().to_string(),
                    enabled,
                    description: None,
                });
            }
        } else if section == "body:json" {
            json_body.push_str(line);
            json_body.push('\n');
        }
    }

    if method.is_empty() || url.is_empty() {
        return None;
    }

    let (clean_url, query) = split_query_params(&url);
    let body = if json_body.trim().is_empty() {
        RequestBody::None
    } else {
        RequestBody::Json {
            content: json_body.trim().to_string(),
        }
    };

    Some(RequestFile {
        format_version: CURRENT_FORMAT_VERSION.into(),
        info: InfoBlock {
            name,
            description: Some("Imported from Bruno".into()),
            version: None,
            tags: vec!["bruno".into()],
        },
        request: RequestDefinition {
            method,
            url: clean_url,
            headers,
            query,
            auth: AuthConfig::Inherit,
            body,
        },
        settings: None,
        variables: BTreeMap::new(),
        scripts: None,
        tests: Vec::new(),
        examples: Vec::new(),
    })
}

fn split_query_params(raw_url: &str) -> (String, Vec<QueryParam>) {
    let Some((base, qs)) = raw_url.split_once('?') else {
        return (raw_url.to_string(), Vec::new());
    };
    let params = qs
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            QueryParam {
                key: urlencoding::decode(k)
                    .map(|s| s.into_owned())
                    .unwrap_or_else(|_| k.into()),
                value: urlencoding::decode(v)
                    .map(|s| s.into_owned())
                    .unwrap_or_else(|_| v.into()),
                enabled: true,
                description: None,
            }
        })
        .collect();
    (base.to_string(), params)
}

fn shell_split(input: &str) -> SolarisResult<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut chars = input.chars().peekable();
    let mut in_single = false;
    let mut in_double = false;

    while let Some(c) = chars.next() {
        if in_single {
            if c == '\'' {
                in_single = false;
            } else {
                current.push(c);
            }
        } else if in_double {
            if c == '\\' {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            } else if c == '"' {
                in_double = false;
            } else {
                current.push(c);
            }
        } else {
            match c {
                '\'' => in_single = true,
                '"' => in_double = true,
                '\\' => {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                }
                ch if ch.is_whitespace() => {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                }
                ch => current.push(ch),
            }
        }
    }
    if in_single || in_double {
        return Err(SolarisError::Import(
            "Unclosed quote in cURL command".into(),
        ));
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parses_curl_command_accurately() {
        let cmd = r#"curl -X POST 'https://api.example.com/users?role=admin' -H 'Authorization: Bearer tok' -H 'Content-Type: application/json' -d '{"name":"Ada"}'"#;
        let (req, _) = parse_curl(cmd).unwrap();
        assert_eq!(req.request.method, "POST");
        assert_eq!(req.request.url, "https://api.example.com/users");
        assert_eq!(req.request.query[0].key, "role");
        assert_eq!(req.request.headers.len(), 2);
        assert!(matches!(req.request.body, RequestBody::Json { .. }));
    }

    #[test]
    fn imports_postman_and_openapi_collections() {
        let tmp = tempdir().unwrap();
        let pm = r#"{
            "info": { "name": "Demo API" },
            "item": [{ "name": "List Users", "request": { "method": "GET", "url": "https://api.example.com/users" } }]
        }"#;
        let r1 = import_postman_collection(pm, tmp.path()).unwrap();
        assert_eq!(r1.requests_imported, 1);

        let oas = r#"
openapi: "3.0.3"
info:
  title: Pet API
  version: "1.0.0"
servers:
  - url: https://pets.example.com
paths:
  /pets:
    get:
      summary: List pets
      tags: [pets]
"#;
        let r2 = import_openapi(oas, tmp.path()).unwrap();
        assert_eq!(r2.requests_imported, 1);
    }
}
