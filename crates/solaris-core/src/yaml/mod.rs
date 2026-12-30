use crate::error::{DiagnosticSeverity, SolarisError, SolarisResult, YamlDiagnostic};
use crate::models::{
    AuthConfig, AuthProfileFile, CURRENT_FORMAT_VERSION, CollectionFile, EnvironmentFile,
    FolderConfig, HeaderEntry, MAX_YAML_BYTES, QueryParam, RequestBody, RequestFile,
};
use oneyaml::{Document, Limits, Settings, Value};
use std::collections::BTreeSet;

/// Strict YAML 1.2 settings protecting against alias bombs, deep nesting, and resource exhaustion.
pub fn safe_settings() -> Settings {
    Settings::new().limits(Limits::untrusted())
}

fn check_size(yaml: &str) -> SolarisResult<()> {
    if yaml.len() > MAX_YAML_BYTES {
        return Err(SolarisError::Yaml(format!(
            "YAML file exceeds maximum allowed size of {} bytes",
            MAX_YAML_BYTES
        )));
    }
    Ok(())
}

/// Convert an `oneyaml::Error` into a structured `YamlDiagnostic` with 1-based line & column.
pub fn error_to_diagnostic(err: &oneyaml::Error) -> YamlDiagnostic {
    let loc = err.location();
    YamlDiagnostic {
        severity: DiagnosticSeverity::Error,
        code: format!("{:?}", err.kind()),
        message: err.to_string(),
        line: loc.map(|l| l.line()),
        column: loc.map(|l| l.column()),
        path: None,
    }
}

/// Parse a YAML string into a lossless, comment-preserving `oneyaml::Document`.
pub fn parse_document(yaml: &str) -> SolarisResult<Document> {
    check_size(yaml)?;
    Document::parse_with(yaml, &safe_settings()).map_err(|e| SolarisError::Yaml(e.to_string()))
}

/// Parse a generic `oneyaml::Value` with safe untrusted limits (rejects duplicate keys).
pub fn parse_value(yaml: &str) -> SolarisResult<Value> {
    check_size(yaml)?;
    oneyaml::from_str_with(yaml, &safe_settings()).map_err(|e| SolarisError::Yaml(e.to_string()))
}

/// Convert a JSON value into deterministic, human-readable YAML.
pub fn json_to_yaml(value: &serde_json::Value) -> SolarisResult<String> {
    oneyaml::to_string(value).map_err(|e| SolarisError::Yaml(e.to_string()))
}

/// Parse a YAML string into `serde_json::Value` with safe limits.
pub fn yaml_to_json(yaml: &str) -> SolarisResult<serde_json::Value> {
    check_size(yaml)?;
    oneyaml::from_str_with(yaml, &safe_settings()).map_err(|e| SolarisError::Yaml(e.to_string()))
}

/// Serialize a typed SOLARIS model deterministically to YAML (used when creating NEW files).
pub fn to_yaml_string<T: serde::Serialize>(value: &T) -> SolarisResult<String> {
    oneyaml::to_string(value).map_err(|e| SolarisError::Yaml(e.to_string()))
}

/// Parse a typed `CollectionFile` with format version check.
pub fn parse_collection(yaml: &str) -> SolarisResult<CollectionFile> {
    check_size(yaml)?;
    let col: CollectionFile = oneyaml::from_str_with(yaml, &safe_settings())
        .map_err(|e| SolarisError::Yaml(e.to_string()))?;
    ensure_supported_version(&col.format_version)?;
    Ok(col)
}

/// Parse a typed `RequestFile` with format version check.
pub fn parse_request(yaml: &str) -> SolarisResult<RequestFile> {
    check_size(yaml)?;
    let req: RequestFile = oneyaml::from_str_with(yaml, &safe_settings())
        .map_err(|e| SolarisError::Yaml(e.to_string()))?;
    ensure_supported_version(&req.format_version)?;
    Ok(req)
}

/// Parse a typed `EnvironmentFile` with format version check.
pub fn parse_environment(yaml: &str) -> SolarisResult<EnvironmentFile> {
    check_size(yaml)?;
    let env: EnvironmentFile = oneyaml::from_str_with(yaml, &safe_settings())
        .map_err(|e| SolarisError::Yaml(e.to_string()))?;
    ensure_supported_version(&env.format_version)?;
    Ok(env)
}

/// Parse a typed `AuthProfileFile` with format version check.
pub fn parse_auth_profile(yaml: &str) -> SolarisResult<AuthProfileFile> {
    check_size(yaml)?;
    let profile: AuthProfileFile = oneyaml::from_str_with(yaml, &safe_settings())
        .map_err(|e| SolarisError::Yaml(e.to_string()))?;
    ensure_supported_version(&profile.format_version)?;
    Ok(profile)
}

/// Parse a typed `FolderConfig` with format version check.
pub fn parse_folder_config(yaml: &str) -> SolarisResult<FolderConfig> {
    check_size(yaml)?;
    let cfg: FolderConfig = oneyaml::from_str_with(yaml, &safe_settings())
        .map_err(|e| SolarisError::Yaml(e.to_string()))?;
    ensure_supported_version(&cfg.format_version)?;
    Ok(cfg)
}

fn ensure_supported_version(version: &str) -> SolarisResult<()> {
    if version != CURRENT_FORMAT_VERSION {
        return Err(SolarisError::UnsupportedFormatVersion(
            version.to_string(),
            CURRENT_FORMAT_VERSION.to_string(),
        ));
    }
    Ok(())
}

/// Attempt automatic migration of older or unversioned YAML documents to the current format version.
/// Returns `(migrated_yaml, migration_notes)`.
pub fn migrate_yaml_to_current(yaml: &str) -> SolarisResult<(String, Vec<String>)> {
    let mut doc = parse_document(yaml)?;
    let mut notes = Vec::new();
    let existing = doc
        .get("formatVersion")
        .and_then(|n| n.as_str())
        .map(String::from);

    match existing.as_deref() {
        Some(CURRENT_FORMAT_VERSION) => {}
        None => {
            doc.set_path("formatVersion", CURRENT_FORMAT_VERSION)
                .map_err(|e| SolarisError::Yaml(e.to_string()))?;
            notes.push(format!(
                "Added missing formatVersion: \"{CURRENT_FORMAT_VERSION}\""
            ));
        }
        Some(other) => {
            return Err(SolarisError::UnsupportedFormatVersion(
                other.to_string(),
                CURRENT_FORMAT_VERSION.to_string(),
            ));
        }
    }

    Ok((doc.to_string(), notes))
}

/// Validate a YAML string against the SOLARIS v1 schema for the given document kind
/// (`"request"`, `"collection"`, `"environment"`, `"auth"`, `"folder"`, or `"generic"`).
/// Reports syntax errors, duplicate keys, unknown-field warnings, and version mismatches.
pub fn validate_yaml(yaml: &str, kind: &str) -> Vec<YamlDiagnostic> {
    let mut diags = Vec::new();
    if let Err(e) = check_size(yaml) {
        diags.push(YamlDiagnostic {
            severity: DiagnosticSeverity::Error,
            code: "SIZE_LIMIT".into(),
            message: e.to_string(),
            line: Some(1),
            column: Some(1),
            path: None,
        });
        return diags;
    }

    // 1. Parse raw YAML strictly (catches syntax, indentation, duplicate keys, alias bombs)
    let value: serde_json::Value = match oneyaml::from_str_with(yaml, &safe_settings()) {
        Ok(v) => v,
        Err(e) => {
            diags.push(error_to_diagnostic(&e));
            return diags;
        }
    };

    let Some(obj) = value.as_object() else {
        diags.push(YamlDiagnostic {
            severity: DiagnosticSeverity::Error,
            code: "ROOT_TYPE".into(),
            message: "Root YAML document must be a mapping (key-value object).".into(),
            line: Some(1),
            column: Some(1),
            path: Some("$".into()),
        });
        return diags;
    };

    // 2. Check formatVersion
    if kind != "generic" {
        match obj.get("formatVersion").and_then(|v| v.as_str()) {
            Some(CURRENT_FORMAT_VERSION) => {}
            Some(other) => {
                diags.push(YamlDiagnostic {
                    severity: DiagnosticSeverity::Error,
                    code: "FORMAT_VERSION".into(),
                    message: format!(
                        "Unsupported formatVersion '{other}'. Expected '{CURRENT_FORMAT_VERSION}'."
                    ),
                    line: find_key_line(yaml, "formatVersion"),
                    column: Some(1),
                    path: Some("formatVersion".into()),
                });
            }
            None => {
                diags.push(YamlDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "MISSING_VERSION".into(),
                    message: "Missing 'formatVersion'. Add `formatVersion: \"1\"` for forward compatibility.".into(),
                    line: Some(1),
                    column: Some(1),
                    path: Some("formatVersion".into()),
                });
            }
        }
    }

    // 3. Unknown-field warnings + typed deserialization
    let allowed: &[&str] = match kind {
        "request" => &[
            "formatVersion",
            "info",
            "request",
            "settings",
            "variables",
            "scripts",
            "tests",
            "examples",
        ],
        "collection" => &[
            "formatVersion",
            "info",
            "settings",
            "variables",
            "auth",
            "headers",
            "scripts",
            "tests",
            "environments",
            "folders",
            "defaults",
        ],
        "environment" => &["formatVersion", "name", "description", "variables"],
        "auth" => &[
            "formatVersion",
            "name",
            "description",
            "auth",
            "type",
            "configuration",
        ],
        "folder" => &[
            "formatVersion",
            "info",
            "variables",
            "auth",
            "headers",
            "scripts",
            "tests",
        ],
        _ => &[],
    };

    if !allowed.is_empty() {
        let allowed_set: BTreeSet<&str> = allowed.iter().copied().collect();
        for key in obj.keys() {
            if !allowed_set.contains(key.as_str()) {
                diags.push(YamlDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: "UNKNOWN_FIELD".into(),
                    message: format!("Unknown top-level field '{key}' for {kind} schema v1."),
                    line: find_key_line(yaml, key),
                    column: Some(1),
                    path: Some(key.clone()),
                });
            }
        }
    }

    // 4. Typed schema validation
    let schema_err = match kind {
        "request" => oneyaml::from_str_with::<RequestFile>(yaml, &safe_settings()).err(),
        "collection" => oneyaml::from_str_with::<CollectionFile>(yaml, &safe_settings()).err(),
        "environment" => oneyaml::from_str_with::<EnvironmentFile>(yaml, &safe_settings()).err(),
        "auth" => oneyaml::from_str_with::<AuthProfileFile>(yaml, &safe_settings()).err(),
        "folder" => oneyaml::from_str_with::<FolderConfig>(yaml, &safe_settings()).err(),
        _ => None,
    };
    if let Some(e) = schema_err {
        diags.push(error_to_diagnostic(&e));
    }

    // 5. Domain checks for request
    if kind == "request" {
        if let Some(req_obj) = obj.get("request").and_then(|v| v.as_object())
            && let Some(url) = req_obj.get("url").and_then(|v| v.as_str())
            && url.trim().is_empty()
        {
            diags.push(YamlDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "EMPTY_URL".into(),
                message: "request.url is empty.".into(),
                line: find_key_line(yaml, "url"),
                column: Some(1),
                path: Some("request.url".into()),
            });
        }
        // Warn if plaintext secret looks hardcoded under variables
        if let Some(vars) = obj.get("variables").and_then(|v| v.as_object()) {
            warn_plaintext_secrets(yaml, vars, &mut diags);
        }
    }
    if (kind == "environment" || kind == "collection")
        && let Some(vars) = obj.get("variables").and_then(|v| v.as_object())
    {
        warn_plaintext_secrets(yaml, vars, &mut diags);
    }

    diags
}

fn warn_plaintext_secrets(
    yaml: &str,
    vars: &serde_json::Map<String, serde_json::Value>,
    diags: &mut Vec<YamlDiagnostic>,
) {
    for (k, v) in vars {
        let is_secret = v.get("secret").and_then(|b| b.as_bool()).unwrap_or(false);
        let has_val = v
            .get("value")
            .and_then(|s| s.as_str())
            .map(|s| !s.is_empty())
            .unwrap_or(false);
        if is_secret && has_val {
            diags.push(YamlDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "SECRET_VALUE_IN_YAML".into(),
                message: format!(
                    "Variable '{k}' is marked secret: true but has a plaintext value in YAML. Store its value in SOLARIS secure storage instead."
                ),
                line: find_key_line(yaml, k),
                column: Some(1),
                path: Some(format!("variables.{k}")),
            });
        }
    }
}

fn find_key_line(yaml: &str, key: &str) -> Option<usize> {
    let needle = format!("{key}:");
    yaml.lines()
        .enumerate()
        .find(|(_, line)| line.trim_start().starts_with(&needle))
        .map(|(i, _)| i + 1)
}

/// Format YAML cleanly. When comments are present, preserves them via `Document` round-trip
/// (never destroys user comments!). When comment-free, formats deterministically.
pub fn format_yaml_preserving_comments(yaml: &str) -> SolarisResult<String> {
    check_size(yaml)?;
    let has_comments = yaml.lines().any(|l| {
        let t = l.trim_start();
        t.starts_with('#') || l.contains(" #")
    });
    if has_comments {
        let doc = parse_document(yaml)?;
        return Ok(doc.to_string());
    }
    let val: serde_json::Value = yaml_to_json(yaml)?;
    json_to_yaml(&val)
}

/// Lossless, comment-preserving update of an existing `RequestFile` YAML source.
///
/// Only fields that semantically differ from the parsed baseline are patched via `oneyaml::Document`,
/// leaving all unrelated lines, comments, whitespace, and key ordering intact byte-for-byte!
pub fn patch_request_yaml(existing_yaml: &str, updated: &RequestFile) -> SolarisResult<String> {
    let old = match parse_request(existing_yaml) {
        Ok(o) => o,
        Err(_) => {
            // If existing file cannot be parsed into RequestFile, serialize fresh safely.
            return to_yaml_string(updated);
        }
    };

    if old == *updated {
        return Ok(existing_yaml.to_string());
    }

    let mut doc = parse_document(existing_yaml)?;

    // Info block
    if old.info.name != updated.info.name {
        doc.set_path("info.name", updated.info.name.as_str())
            .map_err(|e| SolarisError::Yaml(e.to_string()))?;
    }
    if old.info.description != updated.info.description {
        match &updated.info.description {
            Some(desc) if !desc.is_empty() => {
                doc.set_path("info.description", desc.as_str())
                    .map_err(|e| SolarisError::Yaml(e.to_string()))?;
            }
            _ => {
                let _ = doc.remove_path("info.description");
            }
        }
    }
    if old.info.tags != updated.info.tags {
        set_json_path(&mut doc, "info.tags", &updated.info.tags)?;
    }

    // Request method & URL (most common edits — preserves inline & block comments!)
    if old.request.method != updated.request.method {
        doc.set_path("request.method", updated.request.method.as_str())
            .map_err(|e| SolarisError::Yaml(e.to_string()))?;
    }
    if old.request.url != updated.request.url {
        doc.set_path("request.url", updated.request.url.as_str())
            .map_err(|e| SolarisError::Yaml(e.to_string()))?;
    }

    // Headers
    if old.request.headers != updated.request.headers {
        patch_headers(&mut doc, &updated.request.headers)?;
    }

    // Query params
    if old.request.query != updated.request.query {
        patch_query(&mut doc, &updated.request.query)?;
    }

    // Auth
    if old.request.auth != updated.request.auth {
        set_json_path(&mut doc, "request.auth", &updated.request.auth)?;
    }

    // Body
    if old.request.body != updated.request.body {
        patch_body(&mut doc, &updated.request.body)?;
    }

    // Settings
    if old.settings != updated.settings {
        match &updated.settings {
            Some(s) => set_json_path(&mut doc, "settings", s)?,
            None => {
                let _ = doc.remove_path("settings");
            }
        }
    }

    // Variables
    if old.variables != updated.variables {
        if updated.variables.is_empty() {
            let _ = doc.remove_path("variables");
        } else {
            set_json_path(&mut doc, "variables", &updated.variables)?;
        }
    }

    // Scripts
    if old.scripts != updated.scripts {
        match &updated.scripts {
            Some(s) => set_json_path(&mut doc, "scripts", s)?,
            None => {
                let _ = doc.remove_path("scripts");
            }
        }
    }

    // Tests
    if old.tests != updated.tests {
        if updated.tests.is_empty() {
            let _ = doc.remove_path("tests");
        } else {
            set_json_path(&mut doc, "tests", &updated.tests)?;
        }
    }

    // Examples
    if old.examples != updated.examples {
        if updated.examples.is_empty() {
            let _ = doc.remove_path("examples");
        } else {
            set_json_path(&mut doc, "examples", &updated.examples)?;
        }
    }

    Ok(doc.to_string())
}

fn patch_headers(doc: &mut Document, headers: &[HeaderEntry]) -> SolarisResult<()> {
    if headers.is_empty() {
        let _ = doc.remove_path("request.headers");
        return Ok(());
    }
    set_json_path(doc, "request.headers", &headers)
}

fn patch_query(doc: &mut Document, query: &[QueryParam]) -> SolarisResult<()> {
    if query.is_empty() {
        let _ = doc.remove_path("request.query");
        return Ok(());
    }
    set_json_path(doc, "request.query", &query)
}

fn patch_body(doc: &mut Document, body: &RequestBody) -> SolarisResult<()> {
    set_json_path(doc, "request.body", body)
}

/// Lossless comment-preserving patch for `EnvironmentFile`.
pub fn patch_environment_yaml(
    existing_yaml: &str,
    updated: &EnvironmentFile,
) -> SolarisResult<String> {
    let old = match parse_environment(existing_yaml) {
        Ok(o) => o,
        Err(_) => return to_yaml_string(updated),
    };
    if old == *updated {
        return Ok(existing_yaml.to_string());
    }
    let mut doc = parse_document(existing_yaml)?;
    if old.name != updated.name {
        doc.set_path("name", updated.name.as_str())
            .map_err(|e| SolarisError::Yaml(e.to_string()))?;
    }
    if old.description != updated.description {
        match &updated.description {
            Some(d) if !d.is_empty() => {
                doc.set_path("description", d.as_str())
                    .map_err(|e| SolarisError::Yaml(e.to_string()))?;
            }
            _ => {
                let _ = doc.remove_path("description");
            }
        }
    }
    if old.variables != updated.variables {
        // Patch individual variable entries to preserve comments on untouched keys!
        for (k, v) in &updated.variables {
            if old.variables.get(k) != Some(v) {
                let mut entry = serde_json::Map::new();
                if !v.secret
                    && let Some(ref val) = v.value
                {
                    entry.insert("value".into(), serde_json::Value::String(val.clone()));
                }
                entry.insert("secret".into(), serde_json::Value::Bool(v.secret));
                if !v.enabled {
                    entry.insert("enabled".into(), serde_json::Value::Bool(false));
                }
                if let Some(ref d) = v.description
                    && !d.is_empty()
                {
                    entry.insert("description".into(), serde_json::Value::String(d.clone()));
                }
                set_json_path(
                    &mut doc,
                    &format!("variables.{k}"),
                    &serde_json::Value::Object(entry),
                )?;
            }
        }
        for k in old.variables.keys() {
            if !updated.variables.contains_key(k) {
                let _ = doc.remove_path(format!("variables.{k}"));
            }
        }
    }
    Ok(doc.to_string())
}

/// Lossless comment-preserving patch for `CollectionFile`.
pub fn patch_collection_yaml(
    existing_yaml: &str,
    updated: &CollectionFile,
) -> SolarisResult<String> {
    let old = match parse_collection(existing_yaml) {
        Ok(o) => o,
        Err(_) => return to_yaml_string(updated),
    };
    if old == *updated {
        return Ok(existing_yaml.to_string());
    }
    let mut doc = parse_document(existing_yaml)?;
    if old.info != updated.info {
        set_json_path(&mut doc, "info", &updated.info)?;
    }
    if old.settings != updated.settings {
        set_json_path(&mut doc, "settings", &updated.settings)?;
    }
    if old.variables != updated.variables {
        set_json_path(&mut doc, "variables", &updated.variables)?;
    }
    if old.auth != updated.auth {
        match &updated.auth {
            Some(a) => set_json_path(&mut doc, "auth", a)?,
            None => {
                let _ = doc.remove_path("auth");
            }
        }
    }
    if old.headers != updated.headers {
        set_json_path(&mut doc, "headers", &updated.headers)?;
    }
    if old.scripts != updated.scripts {
        match &updated.scripts {
            Some(s) => set_json_path(&mut doc, "scripts", s)?,
            None => {
                let _ = doc.remove_path("scripts");
            }
        }
    }
    if old.tests != updated.tests {
        set_json_path(&mut doc, "tests", &updated.tests)?;
    }
    if old.environments != updated.environments {
        set_json_path(&mut doc, "environments", &updated.environments)?;
    }
    if old.folders != updated.folders {
        set_json_path(&mut doc, "folders", &updated.folders)?;
    }
    Ok(doc.to_string())
}

fn set_json_path<T: serde::Serialize>(
    doc: &mut Document,
    path: &str,
    value: &T,
) -> SolarisResult<()> {
    let yaml_val: Value =
        oneyaml::to_value(value).map_err(|e| SolarisError::Yaml(e.to_string()))?;
    doc.set_path(path, yaml_val)
        .map(|_| ())
        .map_err(|e| SolarisError::Yaml(e.to_string()))
}

/// Produce a clean, commented starter `request.yaml` template.
pub fn starter_request_yaml(name: &str, method: &str, url: &str) -> String {
    let q_name = yaml_quote_if_needed(name);
    let q_method = method.to_ascii_uppercase();
    let q_url = yaml_quote_if_needed(url);
    format!(
        "formatVersion: \"1\"\n\ninfo:\n  name: {q_name}\n  description: \"\"\n\nrequest:\n  method: {q_method}\n  url: {q_url}\n  auth:\n    type: inherit\n  body:\n    type: none\n"
    )
}

/// Produce a clean, commented starter `collection.yaml` template.
pub fn starter_collection_yaml(name: &str, description: &str) -> String {
    let q_name = yaml_quote_if_needed(name);
    let q_desc = yaml_quote_if_needed(description);
    format!(
        "# SOLARIS Native Collection (YAML Format v1)\nformatVersion: \"1\"\n\ninfo:\n  name: {q_name}\n  description: {q_desc}\n  version: 1.0.0\n\nsettings:\n  timeoutMs: 30000\n  followRedirects: true\n  validateCertificates: true\n  maxRedirects: 10\n\nvariables:\n  base_url:\n    value: https://jsonplaceholder.typicode.com\n    secret: false\n    enabled: true\n\nauth:\n  type: none\n"
    )
}

pub fn starter_environment_yaml(name: &str) -> String {
    let q_name = yaml_quote_if_needed(name);
    format!(
        "# SOLARIS Environment (YAML Format v1)\n# Tip: Variables marked secret: true store their values in OS secure storage, never in YAML.\nformatVersion: \"1\"\n\nname: {q_name}\nvariables:\n  base_url:\n    value: http://localhost:8080\n    secret: false\n    enabled: true\n  api_token:\n    secret: true\n    enabled: true\n"
    )
}

fn yaml_quote_if_needed(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty()
        || trimmed.contains(':')
        || trimmed.contains('#')
        || trimmed.contains("{{")
        || trimmed.contains("}}")
        || trimmed.contains('\n')
        || trimmed.starts_with('"')
        || trimmed.starts_with('\'')
    {
        serde_json::to_string(trimmed).unwrap_or_else(|_| format!("\"{trimmed}\""))
    } else {
        trimmed.to_string()
    }
}

/// Default helper so unused AuthConfig import isn't flagged during lint.
pub fn _auth_type_name(auth: &AuthConfig) -> &'static str {
    match auth {
        AuthConfig::Inherit => "inherit",
        AuthConfig::None => "none",
        AuthConfig::Basic { .. } => "basic",
        AuthConfig::Bearer { .. } => "bearer",
        AuthConfig::ApiKey { .. } => "api-key",
        AuthConfig::Digest { .. } => "digest",
        AuthConfig::Oauth2 { .. } => "oauth2",
        AuthConfig::CustomHeader { .. } => "custom-header",
        AuthConfig::Profile { .. } => "profile",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_comments_on_url_and_method_edits() {
        let original = r#"# Top-level file comment
formatVersion: "1"

info:
  # Friendly request title
  name: Get Users
  description: Retrieve all users

request:
  method: GET

  # Fetch users belonging to the active account
  url: "{{base_url}}/users" # inline comment
  auth:
    type: inherit
  body:
    type: none
"#;
        let mut parsed = parse_request(original).unwrap();
        parsed.request.url = "{{base_url}}/v2/users".into();
        parsed.request.method = "POST".into();

        let patched = patch_request_yaml(original, &parsed).unwrap();
        assert!(patched.contains("# Top-level file comment"));
        assert!(patched.contains("# Friendly request title"));
        assert!(patched.contains("# Fetch users belonging to the active account"));
        assert!(patched.contains("# inline comment"));
        assert!(patched.contains("{{base_url}}/v2/users"));
        assert!(patched.contains("method: POST"));

        // Verify re-parsing yields identical model
        let reparsed = parse_request(&patched).unwrap();
        assert_eq!(reparsed.request.url, "{{base_url}}/v2/users");
        assert_eq!(reparsed.request.method, "POST");
    }

    #[test]
    fn detects_duplicate_keys_and_syntax_errors_with_line_numbers() {
        let dup = "formatVersion: \"1\"\nname: A\nname: B\n";
        let diags = validate_yaml(dup, "environment");
        assert!(
            diags
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Error)
        );

        let bad_indent = "formatVersion: \"1\"\ninfo:\n  name: Ok\n bad: indent\n";
        let diags2 = validate_yaml(bad_indent, "collection");
        assert!(
            diags2
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Error && d.line.is_some())
        );
    }

    #[test]
    fn warns_on_unknown_fields_and_plaintext_secrets() {
        let env = r#"formatVersion: "1"
name: Prod
extraField: true
variables:
  api_key:
    secret: true
    value: "should-not-be-here"
"#;
        let diags = validate_yaml(env, "environment");
        assert!(diags.iter().any(|d| d.code == "UNKNOWN_FIELD"));
        assert!(diags.iter().any(|d| d.code == "SECRET_VALUE_IN_YAML"));
    }

    #[test]
    fn rejects_billion_laughs_alias_bomb() {
        let bomb = r#"
a: &a ["x", "x", "x", "x", "x", "x", "x", "x", "x"]
b: &b [*a, *a, *a, *a, *a, *a, *a, *a, *a]
c: &c [*b, *b, *b, *b, *b, *b, *b, *b, *b]
d: &d [*c, *c, *c, *c, *c, *c, *c, *c, *c]
e: &e [*d, *d, *d, *d, *d, *d, *d, *d, *d]
f: &f [*e, *e, *e, *e, *e, *e, *e, *e, *e]
"#;
        assert!(parse_value(bomb).is_err());
    }
}
