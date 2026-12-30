use crate::auth::{apply_auth, build_digest_header};
use crate::error::{SolarisError, SolarisResult};
use crate::graphql::build_graphql_payload;
use crate::models::{
    AuthConfig, CookieRecord, HeaderEntry, HttpResponse, ProxyConfig, RedirectHop, RequestBody,
    RequestFile, RequestSettings, ResolvedRequestPreview, ResponseTiming,
};
use crate::security::{redact_headers, redact_secrets_in_text};
use crate::variables::VariableContext;
use base64::{Engine as _, engine::general_purpose};
use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Certificate, Client, Identity, Method, Proxy, redirect};
use std::collections::BTreeMap;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

/// Execute a single HTTP request using Rust `reqwest` + `rustls` with full control over
/// repeated headers, TLS, proxies, redirects, cancellation, streaming size limits, and Digest retry.
pub async fn execute_request(
    request_id: String,
    req: &RequestFile,
    effective_auth: &AuthConfig,
    settings: &RequestSettings,
    vars: &VariableContext,
    max_response_bytes: usize,
    cancel_token: CancellationToken,
) -> SolarisResult<HttpResponse> {
    let mut missing_vars = Vec::new();
    let (raw_url, m_url) = vars.resolve(&req.request.url);
    missing_vars.extend(m_url);

    let trimmed_url = raw_url.trim();
    if trimmed_url.is_empty() {
        return Err(SolarisError::InvalidUrl("URL cannot be empty".into()));
    }
    let normalized_url = if !trimmed_url.contains("://") {
        format!("http://{trimmed_url}")
    } else {
        trimmed_url.to_string()
    };

    let mut parsed_url = url::Url::parse(&normalized_url)
        .map_err(|e| SolarisError::InvalidUrl(format!("{normalized_url}: {e}")))?;

    // Resolve auth first so API key query params or auth headers are included
    let applied_auth = apply_auth(effective_auth, vars)?;

    // Append enabled query params (preserving order & duplicates)
    {
        let mut qpairs = parsed_url.query_pairs_mut();
        for p in req.request.query.iter().chain(applied_auth.query.iter()) {
            if !p.enabled || p.key.trim().is_empty() {
                continue;
            }
            let (k, mk) = vars.resolve(&p.key);
            let (v, mv) = vars.resolve(&p.value);
            missing_vars.extend(mk);
            missing_vars.extend(mv);
            qpairs.append_pair(&k, &v);
        }
    }

    // Build repeated-safe HeaderEntry list
    let mut all_headers: Vec<HeaderEntry> = Vec::new();
    for h in &req.request.headers {
        if !h.enabled || h.key.trim().is_empty() {
            continue;
        }
        let (k, mk) = vars.resolve(&h.key);
        let (v, mv) = vars.resolve(&h.value);
        missing_vars.extend(mk);
        missing_vars.extend(mv);
        all_headers.push(HeaderEntry {
            key: k,
            value: v,
            enabled: true,
            description: h.description.clone(),
        });
    }
    // Auth headers (avoid duplicating explicit Authorization if user disabled inherit)
    let has_auth_header = all_headers
        .iter()
        .any(|h| h.key.eq_ignore_ascii_case("authorization"));
    for h in applied_auth.headers {
        if h.key.eq_ignore_ascii_case("authorization") && has_auth_header {
            continue;
        }
        all_headers.push(h);
    }

    // Deduplicate missing variables
    missing_vars.sort();
    missing_vars.dedup();

    // Build TLS / Proxy / Redirects client
    let redirects_log = Arc::new(Mutex::new(Vec::<RedirectHop>::new()));
    let client = build_client(settings, redirects_log.clone())?;

    let method = Method::from_str(req.request.method.trim().to_ascii_uppercase().as_str())
        .map_err(|e| {
            SolarisError::Http(format!("Invalid HTTP method '{}': {e}", req.request.method))
        })?;

    let (body_preview, req_builder) = build_request_builder(
        &client,
        method.clone(),
        parsed_url.clone(),
        &all_headers,
        &req.request.body,
        vars,
        &mut missing_vars,
    )?;

    let tls_warning = if !settings.validate_certificates && parsed_url.scheme() == "https" {
        Some("TLS certificate verification is DISABLED for this request. Connection is vulnerable to MITM interception.".into())
    } else {
        None
    };

    let start = Instant::now();
    let send_fut = req_builder.send();

    let mut response = tokio::select! {
        _ = cancel_token.cancelled() => return Err(SolarisError::Cancelled),
        res = send_fut => match res {
            Ok(r) => r,
            Err(e) => {
                if e.is_timeout() {
                    return Err(SolarisError::Timeout(settings.timeout_ms));
                }
                return Err(SolarisError::Http(format_reqwest_error(&e)));
            }
        }
    };

    // Handle HTTP Digest authentication challenge automatically on 401
    if response.status().as_u16() == 401
        && let Some((ref user, ref pass)) = applied_auth.digest_credentials
        && let Some(www_auth) = response
            .headers()
            .get("www-authenticate")
            .and_then(|v| v.to_str().ok())
            .map(String::from)
    {
        let uri_path = match parsed_url.query() {
            Some(q) => format!("{}?{q}", parsed_url.path()),
            None => parsed_url.path().to_string(),
        };
        if let Some(digest_val) =
            build_digest_header(&www_auth, method.as_str(), &uri_path, user, pass, 1)
        {
            let mut retry_headers = all_headers.clone();
            retry_headers.push(HeaderEntry {
                key: "Authorization".into(),
                value: digest_val,
                enabled: true,
                description: Some("Digest authentication".into()),
            });
            let (_, retry_builder) = build_request_builder(
                &client,
                method.clone(),
                parsed_url.clone(),
                &retry_headers,
                &req.request.body,
                vars,
                &mut missing_vars,
            )?;
            response = tokio::select! {
                _ = cancel_token.cancelled() => return Err(SolarisError::Cancelled),
                res = retry_builder.send() => res.map_err(|e| SolarisError::Http(format_reqwest_error(&e)))?
            };
        }
    }

    let ttfb_ms = start.elapsed().as_millis() as u64;
    let status = response.status();
    let status_text = status.canonical_reason().unwrap_or("").to_string();
    let version = format!("{:?}", response.version());
    let effective_url = response.url().to_string();

    // Preserve ALL repeated response headers faithfully
    let mut resp_headers = Vec::new();
    let mut cookies = Vec::new();
    let mut content_type: Option<String> = None;

    for (name, value) in response.headers().iter() {
        let key = name.as_str().to_string();
        let val = value.to_str().unwrap_or("<binary>").to_string();
        if key.eq_ignore_ascii_case("content-type") && content_type.is_none() {
            content_type = Some(val.clone());
        }
        if key.eq_ignore_ascii_case("set-cookie")
            && let Some(c) = parse_set_cookie(&val, response.url().host_str().unwrap_or(""))
        {
            cookies.push(c);
        }
        resp_headers.push(HeaderEntry {
            key,
            value: val,
            enabled: true,
            description: None,
        });
    }

    // Stream response body with strict size cap and cancellation support
    let mut stream = response.bytes_stream();
    let mut body_bytes = Vec::new();
    let mut truncated = false;
    let dl_start = Instant::now();

    while let Some(chunk_res) = tokio::select! {
        _ = cancel_token.cancelled() => return Err(SolarisError::Cancelled),
        item = stream.next() => item,
    } {
        let chunk = chunk_res.map_err(|e| SolarisError::Http(format!("Stream read error: {e}")))?;
        let remaining = max_response_bytes.saturating_sub(body_bytes.len());
        if chunk.len() > remaining {
            body_bytes.extend_from_slice(&chunk[..remaining]);
            truncated = true;
            break;
        }
        body_bytes.extend_from_slice(&chunk);
    }

    let download_ms = dl_start.elapsed().as_millis() as u64;
    let total_ms = start.elapsed().as_millis() as u64;
    let size_bytes = body_bytes.len();

    let is_binary = detect_binary(&content_type, &body_bytes);
    let (body_text, body_base64) = if is_binary {
        (None, Some(general_purpose::STANDARD.encode(&body_bytes)))
    } else {
        (
            Some(String::from_utf8_lossy(&body_bytes).into_owned()),
            None,
        )
    };

    let redirects = redirects_log.lock().map(|g| g.clone()).unwrap_or_default();

    // Build redacted preview so secrets never leak in UI/history previews
    let secret_vals = vars.secret_values();
    let preview_url = redact_secrets_in_text(parsed_url.as_str(), &secret_vals);
    let preview_body = body_preview.map(|b| redact_secrets_in_text(&b, &secret_vals));

    Ok(HttpResponse {
        request_id,
        status: status.as_u16(),
        status_text,
        version,
        headers: resp_headers,
        cookies,
        content_type,
        size_bytes,
        body_text,
        body_base64,
        is_binary,
        truncated,
        effective_url,
        redirects,
        timing: ResponseTiming {
            total_ms,
            ttfb_ms,
            download_ms,
            dns_ms: None,
            connect_ms: None,
            tls_ms: None,
        },
        resolved_request: ResolvedRequestPreview {
            method: method.to_string(),
            url: preview_url,
            headers: redact_headers(&all_headers),
            body_preview: preview_body,
            missing_variables: missing_vars,
        },
        test_results: Vec::new(),
        console_logs: Vec::new(),
        env_updates: BTreeMap::new(),
        tls_warning,
    })
}

fn build_client(
    settings: &RequestSettings,
    redirects_log: Arc<Mutex<Vec<RedirectHop>>>,
) -> SolarisResult<Client> {
    let mut builder = Client::builder()
        .timeout(Duration::from_millis(settings.timeout_ms.max(100)))
        .danger_accept_invalid_certs(!settings.validate_certificates)
        .user_agent("SOLARIS/0.1.0");

    if settings.follow_redirects {
        let max_redirs = settings.max_redirects;
        builder = builder.redirect(redirect::Policy::custom(move |attempt| {
            let status = attempt.status().as_u16();
            let location = attempt.url().to_string();
            let prev = attempt
                .previous()
                .last()
                .map(|u| u.to_string())
                .unwrap_or_default();
            if let Ok(mut log) = redirects_log.lock() {
                log.push(RedirectHop {
                    status,
                    url: prev,
                    location: Some(location),
                });
            }
            if attempt.previous().len() >= max_redirs {
                attempt.error("Too many redirects")
            } else {
                attempt.follow()
            }
        }));
    } else {
        builder = builder.redirect(redirect::Policy::none());
    }

    // Custom CA certificate
    if let Some(ca_path) = settings
        .ca_cert_path
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        let bytes = std::fs::read(ca_path).map_err(|e| SolarisError::Io {
            path: ca_path.to_string(),
            message: format!("Failed to read CA certificate: {e}"),
        })?;
        let cert = Certificate::from_pem(&bytes)
            .or_else(|_| Certificate::from_der(&bytes))
            .map_err(|e| SolarisError::Http(format!("Invalid CA certificate: {e}")))?;
        builder = builder.add_root_certificate(cert);
    }

    // Client certificate (mTLS)
    if let (Some(cert_path), Some(key_path)) = (
        settings
            .client_cert_path
            .as_deref()
            .filter(|s| !s.trim().is_empty()),
        settings
            .client_key_path
            .as_deref()
            .filter(|s| !s.trim().is_empty()),
    ) {
        let mut pem = std::fs::read(cert_path).map_err(|e| SolarisError::Io {
            path: cert_path.to_string(),
            message: format!("Failed to read client certificate: {e}"),
        })?;
        pem.push(b'\n');
        let key_bytes = std::fs::read(key_path).map_err(|e| SolarisError::Io {
            path: key_path.to_string(),
            message: format!("Failed to read client key: {e}"),
        })?;
        pem.extend_from_slice(&key_bytes);
        let identity = Identity::from_pem(&pem)
            .map_err(|e| SolarisError::Http(format!("Invalid client TLS identity: {e}")))?;
        builder = builder.identity(identity);
    }

    // Proxy configuration
    if let Some(ref proxy) = settings.proxy
        && proxy.enabled
        && !proxy.host.trim().is_empty()
    {
        builder = apply_proxy(builder, proxy)?;
    }

    builder
        .build()
        .map_err(|e| SolarisError::Http(format!("Failed to build HTTP client: {e}")))
}

fn apply_proxy(
    mut builder: reqwest::ClientBuilder,
    cfg: &ProxyConfig,
) -> SolarisResult<reqwest::ClientBuilder> {
    let scheme = if cfg.protocol.trim().is_empty() {
        "http"
    } else {
        cfg.protocol.trim()
    };
    let proxy_url = if cfg.port > 0 {
        format!("{scheme}://{}:{}", cfg.host.trim(), cfg.port)
    } else {
        format!("{scheme}://{}", cfg.host.trim())
    };
    let mut proxy = Proxy::all(&proxy_url)
        .map_err(|e| SolarisError::Http(format!("Invalid proxy URL '{proxy_url}': {e}")))?;
    if let (Some(u), Some(p)) = (&cfg.username, &cfg.password)
        && !u.is_empty()
    {
        proxy = proxy.basic_auth(u, p);
    }
    if !cfg.bypass.is_empty() {
        let joined = cfg.bypass.join(",");
        proxy = proxy.no_proxy(reqwest::NoProxy::from_string(&joined));
    }
    builder = builder.proxy(proxy);
    Ok(builder)
}

fn build_request_builder(
    client: &Client,
    method: Method,
    url: url::Url,
    headers: &[HeaderEntry],
    body: &RequestBody,
    vars: &VariableContext,
    missing_vars: &mut Vec<String>,
) -> SolarisResult<(Option<String>, reqwest::RequestBuilder)> {
    let mut hmap = HeaderMap::new();
    let mut has_content_type = false;

    for h in headers {
        let name = HeaderName::from_bytes(h.key.trim().as_bytes())
            .map_err(|e| SolarisError::Http(format!("Invalid header name '{}': {e}", h.key)))?;
        let val = HeaderValue::from_str(&h.value).map_err(|e| {
            SolarisError::Http(format!("Invalid header value for '{}': {e}", h.key))
        })?;
        if name.as_str().eq_ignore_ascii_case("content-type") {
            has_content_type = true;
        }
        hmap.append(name, val);
    }

    let mut builder = client.request(method, url).headers(hmap);
    let mut preview: Option<String> = None;

    match body {
        RequestBody::None => {}
        RequestBody::Json { content } => {
            let (resolved, m) = vars.resolve(content);
            missing_vars.extend(m);
            if !has_content_type {
                builder = builder.header("Content-Type", "application/json");
            }
            preview = Some(resolved.clone());
            builder = builder.body(resolved);
        }
        RequestBody::Xml { content } => {
            let (resolved, m) = vars.resolve(content);
            missing_vars.extend(m);
            if !has_content_type {
                builder = builder.header("Content-Type", "application/xml");
            }
            preview = Some(resolved.clone());
            builder = builder.body(resolved);
        }
        RequestBody::Text { content } => {
            let (resolved, m) = vars.resolve(content);
            missing_vars.extend(m);
            if !has_content_type {
                builder = builder.header("Content-Type", "text/plain");
            }
            preview = Some(resolved.clone());
            builder = builder.body(resolved);
        }
        RequestBody::Html { content } => {
            let (resolved, m) = vars.resolve(content);
            missing_vars.extend(m);
            if !has_content_type {
                builder = builder.header("Content-Type", "text/html");
            }
            preview = Some(resolved.clone());
            builder = builder.body(resolved);
        }
        RequestBody::Javascript { content } => {
            let (resolved, m) = vars.resolve(content);
            missing_vars.extend(m);
            if !has_content_type {
                builder = builder.header("Content-Type", "application/javascript");
            }
            preview = Some(resolved.clone());
            builder = builder.body(resolved);
        }
        RequestBody::Raw {
            content,
            content_type,
        } => {
            let (resolved, m) = vars.resolve(content);
            missing_vars.extend(m);
            if !has_content_type && let Some(ct) = content_type.as_deref().filter(|s| !s.is_empty())
            {
                builder = builder.header("Content-Type", ct);
            }
            preview = Some(resolved.clone());
            builder = builder.body(resolved);
        }
        RequestBody::FormUrlencoded { fields } => {
            let mut pairs = Vec::new();
            for f in fields
                .iter()
                .filter(|f| f.enabled && !f.key.trim().is_empty())
            {
                let (k, mk) = vars.resolve(&f.key);
                let (v, mv) = vars.resolve(&f.value);
                missing_vars.extend(mk);
                missing_vars.extend(mv);
                pairs.push((k, v));
            }
            preview = Some(
                pairs
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join("&"),
            );
            builder = builder.form(&pairs);
        }
        RequestBody::Multipart { fields } => {
            let mut form = reqwest::multipart::Form::new();
            let mut lines = Vec::new();
            for f in fields
                .iter()
                .filter(|f| f.enabled && !f.key.trim().is_empty())
            {
                let (k, mk) = vars.resolve(&f.key);
                missing_vars.extend(mk);
                if f.field_type == "file" {
                    let bytes = std::fs::read(&f.value).map_err(|e| SolarisError::Io {
                        path: f.value.clone(),
                        message: format!("Failed to read multipart file: {e}"),
                    })?;
                    let fname = std::path::Path::new(&f.value)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "file".into());
                    let mut part = reqwest::multipart::Part::bytes(bytes).file_name(fname.clone());
                    if let Some(ct) = f.content_type.as_deref().filter(|s| !s.is_empty()) {
                        part = part
                            .mime_str(ct)
                            .map_err(|e| SolarisError::Http(format!("Invalid MIME type: {e}")))?;
                    }
                    form = form.part(k.clone(), part);
                    lines.push(format!("{k}=@{fname}"));
                } else {
                    let (v, mv) = vars.resolve(&f.value);
                    missing_vars.extend(mv);
                    form = form.text(k.clone(), v.clone());
                    lines.push(format!("{k}={v}"));
                }
            }
            preview = Some(lines.join("\n"));
            builder = builder.multipart(form);
        }
        RequestBody::Binary {
            file_path,
            content_type,
        } => {
            let bytes = std::fs::read(file_path).map_err(|e| SolarisError::Io {
                path: file_path.clone(),
                message: format!("Failed to read binary body file: {e}"),
            })?;
            if !has_content_type {
                let ct = content_type.clone().unwrap_or_else(|| {
                    mime_guess::from_path(file_path)
                        .first_or_octet_stream()
                        .to_string()
                });
                builder = builder.header("Content-Type", ct);
            }
            preview = Some(format!(
                "[Binary file: {file_path} ({} bytes)]",
                bytes.len()
            ));
            builder = builder.body(bytes);
        }
        RequestBody::Graphql {
            query,
            variables,
            operation_name,
        } => {
            let (rq, mq) = vars.resolve(query);
            missing_vars.extend(mq);
            let rvars = variables.as_deref().map(|v| {
                let (rv, mv) = vars.resolve(v);
                missing_vars.extend(mv);
                rv
            });
            let rop = operation_name.as_deref().map(|o| {
                let (ro, mo) = vars.resolve(o);
                missing_vars.extend(mo);
                ro
            });
            let payload = build_graphql_payload(&rq, rvars.as_deref(), rop.as_deref())?;
            if !has_content_type {
                builder = builder.header("Content-Type", "application/json");
            }
            preview = Some(payload.clone());
            builder = builder.body(payload);
        }
    }

    Ok((preview, builder))
}

fn detect_binary(content_type: &Option<String>, bytes: &[u8]) -> bool {
    if let Some(ct) = content_type {
        let lower = ct.to_ascii_lowercase();
        if lower.starts_with("text/")
            || lower.contains("json")
            || lower.contains("xml")
            || lower.contains("javascript")
            || lower.contains("urlencoded")
            || lower.contains("svg")
        {
            return false;
        }
        if lower.starts_with("image/")
            || lower.starts_with("audio/")
            || lower.starts_with("video/")
            || lower.contains("pdf")
            || lower.contains("octet-stream")
            || lower.contains("zip")
            || lower.contains("gzip")
        {
            return true;
        }
    }
    let sample = &bytes[..bytes.len().min(512)];
    sample.contains(&0)
}

fn parse_set_cookie(header: &str, default_domain: &str) -> Option<CookieRecord> {
    let mut parts = header.split(';');
    let first = parts.next()?.trim();
    let (name, value) = first.split_once('=')?;
    let mut domain = default_domain.to_string();
    let mut path = "/".to_string();
    let mut http_only = false;
    let mut secure = false;
    let mut same_site = None;
    let mut expires = None;

    for attr in parts {
        let attr = attr.trim();
        let lower = attr.to_ascii_lowercase();
        if lower == "httponly" {
            http_only = true;
        } else if lower == "secure" {
            secure = true;
        } else if let Some((k, v)) = attr.split_once('=') {
            match k.trim().to_ascii_lowercase().as_str() {
                "domain" => domain = v.trim().to_string(),
                "path" => path = v.trim().to_string(),
                "samesite" => same_site = Some(v.trim().to_string()),
                "max-age" => {
                    if let Ok(secs) = v.trim().parse::<i64>() {
                        expires = Some(chrono::Utc::now().timestamp() + secs);
                    }
                }
                _ => {}
            }
        }
    }

    Some(CookieRecord {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.trim().to_string(),
        value: value.trim().to_string(),
        domain,
        path,
        expires,
        http_only,
        secure,
        same_site,
    })
}

fn format_reqwest_error(e: &reqwest::Error) -> String {
    if e.is_connect() {
        format!("Connection failed: {e}")
    } else if e.is_timeout() {
        format!("Request timed out: {e}")
    } else if e.is_redirect() {
        format!("Redirect error: {e}")
    } else {
        e.to_string()
    }
}
