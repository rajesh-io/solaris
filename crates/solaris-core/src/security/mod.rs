use crate::error::{SolarisError, SolarisResult};
use crate::models::HeaderEntry;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, RwLock};

/// Abstraction for secure OS-backed secret storage (Windows DPAPI/CredMan, macOS Keychain, Linux Secret Service).
pub trait SecretStore: Send + Sync {
    fn get_secret(&self, scope: &str, key: &str) -> SolarisResult<Option<String>>;
    fn set_secret(&self, scope: &str, key: &str, value: &str) -> SolarisResult<()>;
    fn delete_secret(&self, scope: &str, key: &str) -> SolarisResult<()>;
}

/// In-memory secret store used for unit tests or when OS keyring is unavailable.
#[derive(Debug, Default, Clone)]
pub struct InMemorySecretStore {
    inner: Arc<RwLock<HashMap<String, String>>>,
}

impl InMemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn map_key(scope: &str, key: &str) -> String {
        format!("{scope}::{key}")
    }
}

impl SecretStore for InMemorySecretStore {
    fn get_secret(&self, scope: &str, key: &str) -> SolarisResult<Option<String>> {
        let map = self
            .inner
            .read()
            .map_err(|_| SolarisError::Secret("Secret store lock poisoned".into()))?;
        Ok(map.get(&Self::map_key(scope, key)).cloned())
    }

    fn set_secret(&self, scope: &str, key: &str, value: &str) -> SolarisResult<()> {
        let mut map = self
            .inner
            .write()
            .map_err(|_| SolarisError::Secret("Secret store lock poisoned".into()))?;
        map.insert(Self::map_key(scope, key), value.to_string());
        Ok(())
    }

    fn delete_secret(&self, scope: &str, key: &str) -> SolarisResult<()> {
        let mut map = self
            .inner
            .write()
            .map_err(|_| SolarisError::Secret("Secret store lock poisoned".into()))?;
        map.remove(&Self::map_key(scope, key));
        Ok(())
    }
}

/// Compute SHA-256 hex digest of bytes for conflict detection and checksums.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

/// Normalize and verify that `candidate` (relative or absolute) stays strictly inside `root`.
/// Protects against `..` traversal, Windows drive escapes, and symlink escapes when files exist.
pub fn safe_join(root: &Path, relative: &str) -> SolarisResult<PathBuf> {
    let rel_path = Path::new(relative);
    if rel_path.is_absolute() {
        return Err(SolarisError::PathTraversal(relative.to_string()));
    }

    let mut clean = PathBuf::new();
    for component in rel_path.components() {
        match component {
            Component::Normal(c) => clean.push(c),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(SolarisError::PathTraversal(relative.to_string()));
            }
        }
    }

    let joined = root.join(&clean);
    if root.exists() && joined.exists() {
        let canon_root = root.canonicalize().map_err(|e| SolarisError::Io {
            path: root.display().to_string(),
            message: e.to_string(),
        })?;
        let canon_joined = joined.canonicalize().map_err(|e| SolarisError::Io {
            path: joined.display().to_string(),
            message: e.to_string(),
        })?;
        if !canon_joined.starts_with(&canon_root) {
            return Err(SolarisError::PathTraversal(relative.to_string()));
        }
    }

    Ok(joined)
}

/// Check if an HTTP header name is considered sensitive and must be redacted in logs/history/previews.
pub fn is_sensitive_header(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "authorization"
            | "proxy-authorization"
            | "cookie"
            | "set-cookie"
            | "x-api-key"
            | "api-key"
            | "x-auth-token"
            | "x-access-token"
            | "x-csrf-token"
            | "x-xsrf-token"
            | "secret"
    )
}

/// Redact sensitive header values for safe logging, history persistence, and resolved previews.
pub fn redact_headers(headers: &[HeaderEntry]) -> Vec<HeaderEntry> {
    headers
        .iter()
        .map(|h| {
            let value = if is_sensitive_header(&h.key) && !h.value.is_empty() {
                "••••••••".to_string()
            } else {
                h.value.clone()
            };
            HeaderEntry {
                key: h.key.clone(),
                value,
                enabled: h.enabled,
                description: h.description.clone(),
            }
        })
        .collect()
}

/// Mask any secret values appearing inside a string (for previews/logs).
pub fn redact_secrets_in_text(text: &str, secret_values: &[String]) -> String {
    let mut out = text.to_string();
    for secret in secret_values {
        if secret.len() >= 3 {
            out = out.replace(secret.as_str(), "••••••••");
        }
    }
    out
}

/// Sanitize a display name into a safe, portable, Git-friendly file stem.
pub fn slugify_filename(name: &str) -> String {
    let mut slug = String::with_capacity(name.len());
    let mut last_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    let trimmed = slug.trim_end_matches('-').to_string();
    if trimmed.is_empty() {
        "item".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

/// Build a canonical secret scope key for a collection + environment pair.
pub fn secret_scope(collection_root: &str, env_name: Option<&str>) -> String {
    let digest = sha256_hex(collection_root.as_bytes());
    let short = &digest[..16];
    match env_name {
        Some(env) => format!("solaris:{short}:env:{env}"),
        None => format!("solaris:{short}:collection"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_path_traversal() {
        let root = Path::new("/tmp/solaris-test");
        assert!(safe_join(root, "../secret.yaml").is_err());
        assert!(safe_join(root, "folders/../../etc/passwd").is_err());
        assert!(safe_join(root, "/etc/passwd").is_err());
        assert!(safe_join(root, "folders/users/get-users.yaml").is_ok());
    }

    #[test]
    fn redacts_sensitive_headers_and_secrets() {
        let headers = vec![
            HeaderEntry {
                key: "Authorization".into(),
                value: "Bearer super-secret-token".into(),
                enabled: true,
                description: None,
            },
            HeaderEntry {
                key: "Content-Type".into(),
                value: "application/json".into(),
                enabled: true,
                description: None,
            },
        ];
        let redacted = redact_headers(&headers);
        assert_eq!(redacted[0].value, "••••••••");
        assert_eq!(redacted[1].value, "application/json");
        assert_eq!(
            redact_secrets_in_text("token=mysecret123", &["mysecret123".into()]),
            "token=••••••••"
        );
    }

    #[test]
    fn slugifies_safely() {
        assert_eq!(slugify_filename("Get All Users!"), "get-all-users");
        assert_eq!(slugify_filename("../../../"), "item");
        assert_eq!(slugify_filename("Create Order (v2)"), "create-order-v2");
    }
}
