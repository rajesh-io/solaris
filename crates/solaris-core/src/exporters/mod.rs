use crate::error::SolarisResult;
use crate::graphql::build_graphql_payload;
use crate::models::{CollectionFile, RequestBody, RequestFile};
use crate::variables::VariableContext;

/// Generate a POSIX/portable cURL command for a request (with optional variable substitution).
pub fn export_curl(req: &RequestFile, vars: Option<&VariableContext>) -> String {
    let resolve = |s: &str| -> String {
        match vars {
            Some(ctx) => ctx.resolve_redacted(s).0,
            None => s.to_string(),
        }
    };

    let mut url = resolve(&req.request.url);
    let enabled_query: Vec<(String, String)> = req
        .request
        .query
        .iter()
        .filter(|q| q.enabled && !q.key.trim().is_empty())
        .map(|q| (resolve(&q.key), resolve(&q.value)))
        .collect();
    if !enabled_query.is_empty() && !url.contains('?') {
        let qs = enabled_query
            .iter()
            .map(|(k, v)| format!("{}={}", urlencoding::encode(k), urlencoding::encode(v)))
            .collect::<Vec<_>>()
            .join("&");
        url.push('?');
        url.push_str(&qs);
    }

    let mut parts = vec![
        "curl".to_string(),
        "-X".to_string(),
        req.request.method.to_ascii_uppercase(),
        shell_quote(&url),
    ];

    for h in &req.request.headers {
        if h.enabled && !h.key.trim().is_empty() {
            parts.push("-H".to_string());
            parts.push(shell_quote(&format!(
                "{}: {}",
                resolve(&h.key),
                resolve(&h.value)
            )));
        }
    }

    match &req.request.body {
        RequestBody::None => {}
        RequestBody::Json { content }
        | RequestBody::Xml { content }
        | RequestBody::Text { content }
        | RequestBody::Html { content }
        | RequestBody::Javascript { content }
        | RequestBody::Raw { content, .. } => {
            if !content.is_empty() {
                parts.push("--data-raw".to_string());
                parts.push(shell_quote(&resolve(content)));
            }
        }
        RequestBody::FormUrlencoded { fields } => {
            for f in fields.iter().filter(|f| f.enabled) {
                parts.push("--data-urlencode".to_string());
                parts.push(shell_quote(&format!(
                    "{}={}",
                    resolve(&f.key),
                    resolve(&f.value)
                )));
            }
        }
        RequestBody::Multipart { fields } => {
            for f in fields.iter().filter(|f| f.enabled) {
                parts.push("-F".to_string());
                if f.field_type == "file" {
                    parts.push(shell_quote(&format!("{}=@{}", f.key, f.value)));
                } else {
                    parts.push(shell_quote(&format!(
                        "{}={}",
                        resolve(&f.key),
                        resolve(&f.value)
                    )));
                }
            }
        }
        RequestBody::Binary { file_path, .. } => {
            parts.push("--data-binary".to_string());
            parts.push(shell_quote(&format!("@{file_path}")));
        }
        RequestBody::Graphql {
            query,
            variables,
            operation_name,
        } => {
            if let Ok(payload) = build_graphql_payload(
                &resolve(query),
                variables.as_deref(),
                operation_name.as_deref(),
            ) {
                parts.push("--data-raw".to_string());
                parts.push(shell_quote(&payload));
            }
        }
    }

    parts.join(" \\\n  ")
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Export a collection + its requests to a portable Postman Collection v2.1 JSON string.
pub fn export_postman_json(
    collection: &CollectionFile,
    requests: &[(String, RequestFile)],
) -> SolarisResult<String> {
    let items: Vec<serde_json::Value> = requests
        .iter()
        .map(|(_, req)| {
            let headers: Vec<serde_json::Value> = req
                .request
                .headers
                .iter()
                .map(|h| {
                    serde_json::json!({
                        "key": h.key,
                        "value": h.value,
                        "disabled": !h.enabled
                    })
                })
                .collect();

            let body = match &req.request.body {
                RequestBody::None => serde_json::Value::Null,
                RequestBody::Json { content } => serde_json::json!({
                    "mode": "raw",
                    "raw": content,
                    "options": { "raw": { "language": "json" } }
                }),
                RequestBody::Xml { content } => serde_json::json!({
                    "mode": "raw",
                    "raw": content,
                    "options": { "raw": { "language": "xml" } }
                }),
                RequestBody::Text { content }
                | RequestBody::Html { content }
                | RequestBody::Javascript { content }
                | RequestBody::Raw { content, .. } => serde_json::json!({
                    "mode": "raw",
                    "raw": content
                }),
                RequestBody::FormUrlencoded { fields } => serde_json::json!({
                    "mode": "urlencoded",
                    "urlencoded": fields.iter().map(|f| serde_json::json!({
                        "key": f.key, "value": f.value, "disabled": !f.enabled
                    })).collect::<Vec<_>>()
                }),
                RequestBody::Multipart { fields } => serde_json::json!({
                    "mode": "formdata",
                    "formdata": fields.iter().map(|f| serde_json::json!({
                        "key": f.key, "value": f.value, "type": f.field_type, "disabled": !f.enabled
                    })).collect::<Vec<_>>()
                }),
                RequestBody::Graphql {
                    query, variables, ..
                } => serde_json::json!({
                    "mode": "graphql",
                    "graphql": {
                        "query": query,
                        "variables": variables.clone().unwrap_or_default()
                    }
                }),
                RequestBody::Binary { file_path, .. } => serde_json::json!({
                    "mode": "file",
                    "file": { "src": file_path }
                }),
            };

            serde_json::json!({
                "name": req.info.name,
                "request": {
                    "method": req.request.method,
                    "header": headers,
                    "url": { "raw": req.request.url },
                    "body": body,
                    "description": req.info.description
                }
            })
        })
        .collect();

    let variables: Vec<serde_json::Value> = collection
        .variables
        .iter()
        .map(|(k, v)| {
            serde_json::json!({
                "key": k,
                "value": if v.secret { "" } else { v.value.as_deref().unwrap_or("") },
                "type": if v.secret { "secret" } else { "default" }
            })
        })
        .collect();

    let root = serde_json::json!({
        "info": {
            "name": collection.info.name,
            "description": collection.info.description,
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": items,
        "variable": variables
    });

    Ok(serde_json::to_string_pretty(&root)?)
}

/// Export a collection to an OpenAPI 3.0.3 JSON document (convert to YAML via `yaml::json_to_yaml` if desired).
pub fn export_openapi_json(
    collection: &CollectionFile,
    requests: &[(String, RequestFile)],
) -> SolarisResult<String> {
    let mut paths = serde_json::Map::new();
    for (_, req) in requests {
        let parsed_path = if let Ok(u) = url::Url::parse(&req.request.url) {
            u.path().to_string()
        } else {
            // Strip {{base_url}} prefix
            let stripped = req
                .request
                .url
                .split_once("}}")
                .map(|(_, r)| r)
                .unwrap_or(&req.request.url);
            let p = stripped.split('?').next().unwrap_or("/");
            if p.starts_with('/') {
                p.to_string()
            } else {
                format!("/{p}")
            }
        };

        let method = req.request.method.to_ascii_lowercase();
        let entry = paths
            .entry(parsed_path)
            .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
        if let Some(obj) = entry.as_object_mut() {
            let params: Vec<serde_json::Value> = req
                .request
                .query
                .iter()
                .filter(|q| q.enabled)
                .map(|q| {
                    serde_json::json!({
                        "name": q.key,
                        "in": "query",
                        "schema": { "type": "string", "example": q.value }
                    })
                })
                .collect();
            let mut op = serde_json::json!({
                "summary": req.info.name,
                "description": req.info.description.clone().unwrap_or_default(),
                "tags": req.info.tags,
                "responses": {
                    "200": { "description": "Successful response" }
                }
            });
            if !params.is_empty() {
                op["parameters"] = serde_json::Value::Array(params);
            }
            obj.insert(method, op);
        }
    }

    let doc = serde_json::json!({
        "openapi": "3.0.3",
        "info": {
            "title": collection.info.name,
            "version": collection.info.version.clone().unwrap_or_else(|| "1.0.0".into()),
            "description": collection.info.description.clone().unwrap_or_default()
        },
        "paths": paths
    });
    Ok(serde_json::to_string_pretty(&doc)?)
}
