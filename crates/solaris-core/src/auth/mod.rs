use crate::error::{SolarisError, SolarisResult};
use crate::models::{AuthConfig, AuthProfileFile, HeaderEntry, QueryParam};
use crate::variables::VariableContext;
use base64::{Engine as _, engine::general_purpose};
use md5::Md5;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

/// Resolved authentication output applied to an outgoing HTTP request.
#[derive(Debug, Default, Clone)]
pub struct AppliedAuth {
    pub headers: Vec<HeaderEntry>,
    pub query: Vec<QueryParam>,
    pub digest_credentials: Option<(String, String)>,
}

/// Resolve auth inheritance chain: request -> folder -> collection -> profile.
pub fn resolve_effective_auth<'a>(
    request_auth: &'a AuthConfig,
    folder_auth: Option<&'a AuthConfig>,
    collection_auth: Option<&'a AuthConfig>,
    profiles: &'a HashMap<String, AuthProfileFile>,
) -> &'a AuthConfig {
    let chosen = match request_auth {
        AuthConfig::Inherit => match folder_auth {
            Some(AuthConfig::Inherit) | None => collection_auth.unwrap_or(request_auth),
            Some(other) => other,
        },
        other => other,
    };

    if let AuthConfig::Profile { name } = chosen
        && let Some(profile) = profiles.get(name)
    {
        return &profile.auth;
    }
    chosen
}

/// Materialize headers/query params for a resolved `AuthConfig` with variable substitution.
pub fn apply_auth(auth: &AuthConfig, vars: &VariableContext) -> SolarisResult<AppliedAuth> {
    let mut out = AppliedAuth::default();
    match auth {
        AuthConfig::Inherit | AuthConfig::None | AuthConfig::Profile { .. } => {}
        AuthConfig::Basic { username, password } => {
            let (u, _) = vars.resolve(username);
            let (p, _) = vars.resolve(password);
            let encoded = general_purpose::STANDARD.encode(format!("{u}:{p}").as_bytes());
            out.headers.push(HeaderEntry {
                key: "Authorization".into(),
                value: format!("Basic {encoded}"),
                enabled: true,
                description: Some("Basic authentication".into()),
            });
        }
        AuthConfig::Bearer { token, prefix } => {
            let (tok, _) = vars.resolve(token);
            let (pfx, _) = vars.resolve(prefix);
            let pfx_trim = pfx.trim();
            let value = if pfx_trim.is_empty() {
                tok
            } else {
                format!("{pfx_trim} {tok}")
            };
            out.headers.push(HeaderEntry {
                key: "Authorization".into(),
                value,
                enabled: true,
                description: Some("Bearer token".into()),
            });
        }
        AuthConfig::ApiKey { key, value, add_to } => {
            let (k, _) = vars.resolve(key);
            let (v, _) = vars.resolve(value);
            if !k.trim().is_empty() {
                if add_to.eq_ignore_ascii_case("query") {
                    out.query.push(QueryParam {
                        key: k,
                        value: v,
                        enabled: true,
                        description: Some("API key".into()),
                    });
                } else {
                    out.headers.push(HeaderEntry {
                        key: k,
                        value: v,
                        enabled: true,
                        description: Some("API key".into()),
                    });
                }
            }
        }
        AuthConfig::Digest {
            username, password, ..
        } => {
            let (u, _) = vars.resolve(username);
            let (p, _) = vars.resolve(password);
            out.digest_credentials = Some((u, p));
        }
        AuthConfig::Oauth2 { access_token, .. } => {
            if let Some(tok) = access_token {
                let (resolved, _) = vars.resolve(tok);
                if !resolved.is_empty() {
                    out.headers.push(HeaderEntry {
                        key: "Authorization".into(),
                        value: format!("Bearer {resolved}"),
                        enabled: true,
                        description: Some("OAuth 2.0 access token".into()),
                    });
                }
            }
        }
        AuthConfig::CustomHeader { headers } => {
            for h in headers {
                if h.enabled && !h.key.trim().is_empty() {
                    let (k, _) = vars.resolve(&h.key);
                    let (v, _) = vars.resolve(&h.value);
                    out.headers.push(HeaderEntry {
                        key: k,
                        value: v,
                        enabled: true,
                        description: h.description.clone(),
                    });
                }
            }
        }
    }
    Ok(out)
}

/// Build an RFC 7616 HTTP Digest `Authorization` header in response to a `WWW-Authenticate: Digest ...` challenge.
pub fn build_digest_header(
    www_authenticate: &str,
    method: &str,
    uri: &str,
    username: &str,
    password: &str,
    nc: u32,
) -> Option<String> {
    let trimmed = www_authenticate.trim();
    let params_str = trimmed
        .strip_prefix("Digest ")
        .or_else(|| trimmed.strip_prefix("digest "))?;
    let params = parse_auth_params(params_str);
    let realm = params.get("realm")?;
    let nonce = params.get("nonce")?;
    let alg = params
        .get("algorithm")
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_else(|| "MD5".into());
    let qop = params.get("qop").map(|q| {
        q.split(',')
            .map(|s| s.trim())
            .find(|s| *s == "auth")
            .unwrap_or("auth")
            .to_string()
    });

    let hash_fn = |data: &str| -> String {
        if alg.starts_with("SHA-256") {
            hex::encode(Sha256::digest(data.as_bytes()))
        } else {
            hex::encode(Md5::digest(data.as_bytes()))
        }
    };

    let mut cnonce_bytes = [0u8; 8];
    rand::rng().fill_bytes(&mut cnonce_bytes);
    let cnonce = hex::encode(cnonce_bytes);
    let nc_hex = format!("{nc:08x}");

    let ha1 = hash_fn(&format!("{username}:{realm}:{password}"));
    let ha2 = hash_fn(&format!("{method}:{uri}"));
    let response = if let Some(ref q) = qop {
        hash_fn(&format!("{ha1}:{nonce}:{nc_hex}:{cnonce}:{q}:{ha2}"))
    } else {
        hash_fn(&format!("{ha1}:{nonce}:{ha2}"))
    };

    let mut parts = vec![
        format!("username=\"{username}\""),
        format!("realm=\"{realm}\""),
        format!("nonce=\"{nonce}\""),
        format!("uri=\"{uri}\""),
        format!("algorithm={alg}"),
        format!("response=\"{response}\""),
    ];
    if let Some(q) = qop {
        parts.push(format!("qop={q}"));
        parts.push(format!("nc={nc_hex}"));
        parts.push(format!("cnonce=\"{cnonce}\""));
    }
    if let Some(opaque) = params.get("opaque") {
        parts.push(format!("opaque=\"{opaque}\""));
    }

    Some(format!("Digest {}", parts.join(", ")))
}

fn parse_auth_params(input: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut rest = input.trim();
    while !rest.is_empty() {
        let Some(eq) = rest.find('=') else { break };
        let key = rest[..eq]
            .trim()
            .trim_start_matches(',')
            .trim()
            .to_ascii_lowercase();
        rest = rest[eq + 1..].trim();
        let val = if let Some(stripped) = rest.strip_prefix('"') {
            if let Some(end) = stripped.find('"') {
                let v = stripped[..end].to_string();
                rest = stripped[end + 1..].trim_start_matches(',').trim();
                v
            } else {
                let v = stripped.to_string();
                rest = "";
                v
            }
        } else if let Some(comma) = rest.find(',') {
            let v = rest[..comma].trim().to_string();
            rest = rest[comma + 1..].trim();
            v
        } else {
            let v = rest.to_string();
            rest = "";
            v
        };
        if !key.is_empty() {
            map.insert(key, val);
        }
    }
    map
}

/// Generate a PKCE S256 verifier + challenge pair for OAuth 2.0 Authorization Code flow.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PkcePair {
    pub code_verifier: String,
    pub code_challenge: String,
    pub method: String,
    pub state: String,
}

pub fn generate_pkce_pair() -> PkcePair {
    let mut verifier_bytes = [0u8; 32];
    let mut state_bytes = [0u8; 16];
    rand::rng().fill_bytes(&mut verifier_bytes);
    rand::rng().fill_bytes(&mut state_bytes);
    let code_verifier = general_purpose::URL_SAFE_NO_PAD.encode(verifier_bytes);
    let code_challenge =
        general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(code_verifier.as_bytes()));
    let state = general_purpose::URL_SAFE_NO_PAD.encode(state_bytes);
    PkcePair {
        code_verifier,
        code_challenge,
        method: "S256".into(),
        state,
    }
}

/// Build OAuth 2.0 Authorization URL (supports PKCE S256).
pub fn build_oauth_authorization_url(
    auth_url: &str,
    client_id: &str,
    redirect_uri: &str,
    scope: Option<&str>,
    pkce: Option<&PkcePair>,
) -> SolarisResult<String> {
    let mut parsed = url::Url::parse(auth_url)?;
    {
        let mut q = parsed.query_pairs_mut();
        q.append_pair("response_type", "code");
        q.append_pair("client_id", client_id);
        q.append_pair("redirect_uri", redirect_uri);
        if let Some(s) = scope.filter(|s| !s.trim().is_empty()) {
            q.append_pair("scope", s.trim());
        }
        if let Some(p) = pkce {
            q.append_pair("state", &p.state);
            q.append_pair("code_challenge", &p.code_challenge);
            q.append_pair("code_challenge_method", &p.method);
        }
    }
    Ok(parsed.to_string())
}

/// Token response returned by OAuth 2.0 token endpoints.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthTokenResponse {
    pub access_token: String,
    pub token_type: Option<String>,
    pub expires_in: Option<i64>,
    pub expires_at: Option<i64>,
    pub refresh_token: Option<String>,
    pub scope: Option<String>,
}

/// Execute OAuth 2.0 token exchange (`client_credentials`, `authorization_code`, or `refresh_token`).
pub async fn exchange_oauth2_token(
    token_url: &str,
    params: &[(&str, &str)],
    validate_certs: bool,
) -> SolarisResult<OAuthTokenResponse> {
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(!validate_certs)
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| SolarisError::Auth(e.to_string()))?;

    let resp = client
        .post(token_url)
        .form(params)
        .send()
        .await
        .map_err(|e| SolarisError::Auth(format!("Token request failed: {e}")))?;

    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| SolarisError::Auth(e.to_string()))?;

    if !status.is_success() {
        return Err(SolarisError::Auth(format!(
            "Token endpoint returned {status}: {text}"
        )));
    }

    let json: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| SolarisError::Auth(format!("Invalid token JSON: {e}")))?;
    let access_token = json
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| SolarisError::Auth("Token response missing access_token".into()))?
        .to_string();
    let expires_in = json.get("expires_in").and_then(|v| v.as_i64());
    let expires_at = expires_in.map(|secs| chrono::Utc::now().timestamp() + secs);

    Ok(OAuthTokenResponse {
        access_token,
        token_type: json
            .get("token_type")
            .and_then(|v| v.as_str())
            .map(String::from),
        expires_in,
        expires_at,
        refresh_token: json
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .map(String::from),
        scope: json.get("scope").and_then(|v| v.as_str()).map(String::from),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_basic_bearer_and_api_key_headers() {
        let vars = VariableContext::default();
        let basic = apply_auth(
            &AuthConfig::Basic {
                username: "ada".into(),
                password: "secret".into(),
            },
            &vars,
        )
        .unwrap();
        assert!(basic.headers[0].value.starts_with("Basic "));

        let api_key = apply_auth(
            &AuthConfig::ApiKey {
                key: "X-API-Key".into(),
                value: "k123".into(),
                add_to: "query".into(),
            },
            &vars,
        )
        .unwrap();
        assert_eq!(api_key.query[0].key, "X-API-Key");
    }

    #[test]
    fn builds_digest_header_and_pkce() {
        let challenge = "Digest realm=\"api\", nonce=\"abc123\", qop=\"auth\", algorithm=MD5";
        let hdr = build_digest_header(challenge, "GET", "/protected", "user", "pass", 1).unwrap();
        assert!(hdr.starts_with("Digest username=\"user\""));
        assert!(hdr.contains("qop=auth"));

        let pkce = generate_pkce_pair();
        assert_eq!(pkce.method, "S256");
        assert!(!pkce.code_challenge.is_empty());
        let url = build_oauth_authorization_url(
            "https://auth.example.com/authorize",
            "client1",
            "http://127.0.0.1:9876/cb",
            Some("read write"),
            Some(&pkce),
        )
        .unwrap();
        assert!(url.contains("code_challenge="));
    }
}
