use crate::error::{SolarisError, SolarisResult};
use base64::{Engine as _, engine::general_purpose};
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use md5::Md5;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};

/// Format JSON with 2-space indentation.
pub fn format_json(input: &str) -> SolarisResult<String> {
    let val: serde_json::Value = serde_json::from_str(input)?;
    Ok(serde_json::to_string_pretty(&val)?)
}

/// Minify JSON to compact single-line representation.
pub fn minify_json(input: &str) -> SolarisResult<String> {
    let val: serde_json::Value = serde_json::from_str(input)?;
    Ok(serde_json::to_string(&val)?)
}

/// Simple JSON diff returning line-level added/removed/changed summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonDiffEntry {
    pub path: String,
    pub kind: String, // "added" | "removed" | "changed"
    pub left: Option<serde_json::Value>,
    pub right: Option<serde_json::Value>,
}

pub fn diff_json(left: &str, right: &str) -> SolarisResult<Vec<JsonDiffEntry>> {
    let l: serde_json::Value = serde_json::from_str(left)?;
    let r: serde_json::Value = serde_json::from_str(right)?;
    let mut diffs = Vec::new();
    diff_values("$", &l, &r, &mut diffs);
    Ok(diffs)
}

fn diff_values(
    path: &str,
    left: &serde_json::Value,
    right: &serde_json::Value,
    out: &mut Vec<JsonDiffEntry>,
) {
    if left == right {
        return;
    }
    match (left, right) {
        (serde_json::Value::Object(lm), serde_json::Value::Object(rm)) => {
            for (k, lv) in lm {
                let child = format!("{path}.{k}");
                match rm.get(k) {
                    Some(rv) => diff_values(&child, lv, rv, out),
                    None => out.push(JsonDiffEntry {
                        path: child,
                        kind: "removed".into(),
                        left: Some(lv.clone()),
                        right: None,
                    }),
                }
            }
            for (k, rv) in rm {
                if !lm.contains_key(k) {
                    out.push(JsonDiffEntry {
                        path: format!("{path}.{k}"),
                        kind: "added".into(),
                        left: None,
                        right: Some(rv.clone()),
                    });
                }
            }
        }
        (serde_json::Value::Array(la), serde_json::Value::Array(ra)) => {
            let max = la.len().max(ra.len());
            for i in 0..max {
                let child = format!("{path}[{i}]");
                match (la.get(i), ra.get(i)) {
                    (Some(lv), Some(rv)) => diff_values(&child, lv, rv, out),
                    (Some(lv), None) => out.push(JsonDiffEntry {
                        path: child,
                        kind: "removed".into(),
                        left: Some(lv.clone()),
                        right: None,
                    }),
                    (None, Some(rv)) => out.push(JsonDiffEntry {
                        path: child,
                        kind: "added".into(),
                        left: None,
                        right: Some(rv.clone()),
                    }),
                    (None, None) => {}
                }
            }
        }
        _ => out.push(JsonDiffEntry {
            path: path.to_string(),
            kind: "changed".into(),
            left: Some(left.clone()),
            right: Some(right.clone()),
        }),
    }
}

/// Lightweight, predictable JSONPath evaluator supporting `$.a.b[0].c` and wildcards `[*]`.
pub fn eval_json_path(json_text: &str, expr: &str) -> SolarisResult<Vec<serde_json::Value>> {
    let root: serde_json::Value = serde_json::from_str(json_text)?;
    let trimmed = expr.trim();
    if trimmed == "$" || trimmed.is_empty() {
        return Ok(vec![root]);
    }
    let path = trimmed
        .strip_prefix("$.")
        .or_else(|| trimmed.strip_prefix('$'))
        .unwrap_or(trimmed);

    static BRACKET_RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let re = BRACKET_RE.get_or_init(|| Regex::new(r"\[(\*|\d+)\]").expect("valid bracket regex"));

    let mut current = vec![&root];
    for segment in path.split('.') {
        if segment.is_empty() {
            continue;
        }
        let mut next = Vec::new();
        if let Some(bracket_idx) = segment.find('[') {
            let key = &segment[..bracket_idx];
            let rest = &segment[bracket_idx..];
            let mut stage: Vec<&serde_json::Value> = if key.is_empty() {
                current
            } else {
                current.into_iter().filter_map(|v| v.get(key)).collect()
            };
            // Parse chained brackets like [0][1] or [*]
            for cap in re.captures_iter(rest) {
                let idx_str = &cap[1];
                let mut inner = Vec::new();
                for v in stage {
                    if let Some(arr) = v.as_array() {
                        if idx_str == "*" {
                            inner.extend(arr.iter());
                        } else if let Ok(i) = idx_str.parse::<usize>()
                            && let Some(el) = arr.get(i)
                        {
                            inner.push(el);
                        }
                    }
                }
                stage = inner;
            }
            next.extend(stage);
        } else {
            for v in current {
                if segment == "*" {
                    if let Some(obj) = v.as_object() {
                        next.extend(obj.values());
                    } else if let Some(arr) = v.as_array() {
                        next.extend(arr.iter());
                    }
                } else if let Some(child) = v.get(segment) {
                    next.push(child);
                }
            }
        }
        current = next;
    }

    Ok(current.into_iter().cloned().collect())
}

/// Decoded JWT result (explicitly marks signature verification status!).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JwtDecodeResult {
    pub header: serde_json::Value,
    pub payload: serde_json::Value,
    pub signature: String,
    pub algorithm: Option<String>,
    pub expires_at: Option<String>,
    pub is_expired: Option<bool>,
    pub signature_verified: Option<bool>,
    pub note: String,
}

pub fn decode_jwt(token: &str, hmac_secret: Option<&str>) -> SolarisResult<JwtDecodeResult> {
    let parts: Vec<&str> = token.trim().split('.').collect();
    if parts.len() != 3 {
        return Err(SolarisError::InvalidInput(
            "JWT must have exactly 3 dot-separated parts".into(),
        ));
    }
    let header_bytes = general_purpose::URL_SAFE_NO_PAD
        .decode(parts[0])
        .map_err(|e| SolarisError::InvalidInput(format!("Invalid JWT header encoding: {e}")))?;
    let payload_bytes = general_purpose::URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|e| SolarisError::InvalidInput(format!("Invalid JWT payload encoding: {e}")))?;

    let header: serde_json::Value = serde_json::from_slice(&header_bytes)?;
    let payload: serde_json::Value = serde_json::from_slice(&payload_bytes)?;
    let alg = header.get("alg").and_then(|v| v.as_str()).map(String::from);

    let (expires_at, is_expired) = match payload.get("exp").and_then(|v| v.as_i64()) {
        Some(exp) => {
            let dt = DateTime::<Utc>::from_timestamp(exp, 0).map(|d| d.to_rfc3339());
            let expired = Utc::now().timestamp() >= exp;
            (dt, Some(expired))
        }
        None => (None, None),
    };

    let (signature_verified, note) = match hmac_secret.filter(|s| !s.is_empty()) {
        Some(secret) => {
            let signing_input = format!("{}.{}", parts[0], parts[1]);
            let expected_sig = match alg.as_deref() {
                Some("HS256") => {
                    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())
                        .map_err(|e| SolarisError::InvalidInput(e.to_string()))?;
                    mac.update(signing_input.as_bytes());
                    Some(general_purpose::URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
                }
                Some("HS384") => {
                    let mut mac384 = Hmac::<sha2::Sha384>::new_from_slice(secret.as_bytes())
                        .map_err(|e| SolarisError::InvalidInput(e.to_string()))?;
                    mac384.update(signing_input.as_bytes());
                    Some(general_purpose::URL_SAFE_NO_PAD.encode(mac384.finalize().into_bytes()))
                }
                Some("HS512") => {
                    let mut mac512 = Hmac::<Sha512>::new_from_slice(secret.as_bytes())
                        .map_err(|e| SolarisError::InvalidInput(e.to_string()))?;
                    mac512.update(signing_input.as_bytes());
                    Some(general_purpose::URL_SAFE_NO_PAD.encode(mac512.finalize().into_bytes()))
                }
                _ => None,
            };
            match expected_sig {
                Some(sig) if constant_time_eq(sig.as_bytes(), parts[2].as_bytes()) => (
                    Some(true),
                    "HMAC signature verified successfully.".to_string(),
                ),
                Some(_) => (
                    Some(false),
                    "HMAC signature verification FAILED — token signature does not match secret."
                        .to_string(),
                ),
                None => (
                    None,
                    format!(
                        "Algorithm '{}' is not verified locally; decoded payload is UNVERIFIED.",
                        alg.as_deref().unwrap_or("unknown")
                    ),
                ),
            }
        }
        None => (
            None,
            "Signature NOT verified — decoding a JWT does not prove authenticity.".to_string(),
        ),
    };

    Ok(JwtDecodeResult {
        header,
        payload,
        signature: parts[2].to_string(),
        algorithm: alg,
        expires_at,
        is_expired,
        signature_verified,
        note,
    })
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn base64_encode(input: &str) -> String {
    general_purpose::STANDARD.encode(input.as_bytes())
}

pub fn base64_decode(input: &str) -> SolarisResult<String> {
    let bytes = general_purpose::STANDARD
        .decode(input.trim())
        .or_else(|_| general_purpose::URL_SAFE_NO_PAD.decode(input.trim()))
        .map_err(|e| SolarisError::InvalidInput(format!("Invalid Base64: {e}")))?;
    String::from_utf8(bytes)
        .map_err(|e| SolarisError::InvalidInput(format!("Decoded bytes are not valid UTF-8: {e}")))
}

pub fn url_encode(input: &str) -> String {
    urlencoding::encode(input).into_owned()
}

pub fn url_decode(input: &str) -> SolarisResult<String> {
    urlencoding::decode(input)
        .map(|s| s.into_owned())
        .map_err(|e| SolarisError::InvalidInput(format!("Invalid URL encoding: {e}")))
}

pub fn generate_uuid(version: &str) -> String {
    match version {
        "v7" => uuid::Uuid::now_v7().to_string(),
        _ => uuid::Uuid::new_v4().to_string(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HashResult {
    pub md5: String,
    pub sha1: String,
    pub sha256: String,
    pub sha512: String,
}

pub fn compute_hashes(input: &str) -> HashResult {
    let bytes = input.as_bytes();
    let md5 = hex::encode(Md5::digest(bytes));
    let sha1 = hex::encode(Sha1::digest(bytes));
    let sha256 = hex::encode(Sha256::digest(bytes));
    let sha512 = hex::encode(Sha512::digest(bytes));
    HashResult {
        md5,
        sha1,
        sha256,
        sha512,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimestampInfo {
    pub unix_seconds: i64,
    pub unix_millis: i64,
    pub iso_utc: String,
    pub rfc2822: String,
}

pub fn convert_timestamp(input: &str) -> SolarisResult<TimestampInfo> {
    let trimmed = input.trim();
    let dt = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("now") {
        Utc::now()
    } else if let Ok(n) = trimmed.parse::<i64>() {
        if trimmed.len() >= 13 {
            DateTime::<Utc>::from_timestamp_millis(n)
                .ok_or_else(|| SolarisError::InvalidInput("Timestamp out of range".into()))?
        } else {
            DateTime::<Utc>::from_timestamp(n, 0)
                .ok_or_else(|| SolarisError::InvalidInput("Timestamp out of range".into()))?
        }
    } else {
        DateTime::parse_from_rfc3339(trimmed)
            .map(|d| d.with_timezone(&Utc))
            .map_err(|e| SolarisError::InvalidInput(format!("Unrecognized timestamp: {e}")))?
    };

    Ok(TimestampInfo {
        unix_seconds: dt.timestamp(),
        unix_millis: dt.timestamp_millis(),
        iso_utc: dt.to_rfc3339(),
        rfc2822: dt.to_rfc2822(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegexMatchResult {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub groups: Vec<Option<String>>,
}

pub fn test_regex(pattern: &str, text: &str) -> SolarisResult<Vec<RegexMatchResult>> {
    let re = Regex::new(pattern)
        .map_err(|e| SolarisError::InvalidInput(format!("Invalid regex: {e}")))?;
    let mut matches = Vec::new();
    for caps in re.captures_iter(text).take(500) {
        let m = caps.get(0).unwrap();
        let groups = (1..caps.len())
            .map(|i| caps.get(i).map(|g| g.as_str().to_string()))
            .collect();
        matches.push(RegexMatchResult {
            start: m.start(),
            end: m.end(),
            text: m.as_str().to_string(),
            groups,
        });
    }
    Ok(matches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_tools_and_path_work() {
        let j = r#"{"users":[{"id":1,"name":"Ada"},{"id":2,"name":"Bob"}]}"#;
        let names = eval_json_path(j, "$.users[*].name").unwrap();
        assert_eq!(
            names,
            vec![serde_json::json!("Ada"), serde_json::json!("Bob")]
        );
        let diff = diff_json(r#"{"a":1,"b":2}"#, r#"{"a":1,"b":3,"c":4}"#).unwrap();
        assert_eq!(diff.len(), 2);
    }

    #[test]
    fn jwt_decode_never_claims_unverified_as_verified() {
        let header = general_purpose::URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#);
        let payload = general_purpose::URL_SAFE_NO_PAD.encode(r#"{"sub":"42"}"#);
        let signing = format!("{header}.{payload}");
        let mut mac = Hmac::<Sha256>::new_from_slice(b"topsecret").unwrap();
        mac.update(signing.as_bytes());
        let sig = general_purpose::URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        let jwt = format!("{signing}.{sig}");

        let unverified = decode_jwt(&jwt, None).unwrap();
        assert_eq!(unverified.signature_verified, None);
        assert!(unverified.note.contains("NOT verified"));

        let verified = decode_jwt(&jwt, Some("topsecret")).unwrap();
        assert_eq!(verified.signature_verified, Some(true));

        let wrong = decode_jwt(&jwt, Some("wrong")).unwrap();
        assert_eq!(wrong.signature_verified, Some(false));
    }

    #[test]
    fn encoding_hashes_and_regex_work() {
        assert_eq!(base64_decode(&base64_encode("solaris")).unwrap(), "solaris");
        assert_eq!(url_decode(&url_encode("a b&c=1")).unwrap(), "a b&c=1");
        assert_eq!(compute_hashes("abc").sha256.len(), 64);
        assert_eq!(test_regex(r"(\w+)=(\d+)", "a=1 b=2").unwrap().len(), 2);
    }
}
