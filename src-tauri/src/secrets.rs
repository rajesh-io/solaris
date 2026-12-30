use keyring::Entry;
use solaris_core::security::{InMemorySecretStore, SecretStore};
use solaris_core::{SolarisError, SolarisResult};

/// OS-backed secret store using Windows Credential Manager / DPAPI on Windows,
/// Secret Service on Linux, and Keychain on macOS.
/// Falls back to an ephemeral in-memory map if the OS daemon is unavailable (e.g. headless CI).
pub struct OsSecretStore {
    fallback: InMemorySecretStore,
    service: String,
}

impl OsSecretStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            fallback: InMemorySecretStore::new(),
            service: service.into(),
        }
    }

    fn entry(&self, scope: &str, key: &str) -> SolarisResult<Entry> {
        let account = format!("{scope}::{key}");
        Entry::new(&self.service, &account).map_err(|e| SolarisError::Secret(e.to_string()))
    }
}

impl SecretStore for OsSecretStore {
    fn get_secret(&self, scope: &str, key: &str) -> SolarisResult<Option<String>> {
        match self.entry(scope, key).and_then(|e| match e.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(SolarisError::Secret(err.to_string())),
        }) {
            Ok(Some(v)) => Ok(Some(v)),
            Ok(None) => self.fallback.get_secret(scope, key),
            Err(_) => self.fallback.get_secret(scope, key),
        }
    }

    fn set_secret(&self, scope: &str, key: &str, value: &str) -> SolarisResult<()> {
        match self.entry(scope, key) {
            Ok(e) => match e.set_password(value) {
                Ok(()) => Ok(()),
                Err(err) => {
                    tracing::warn!("OS keyring write unavailable, using session store: {err}");
                    self.fallback.set_secret(scope, key, value)
                }
            },
            Err(err) => {
                tracing::warn!("OS keyring init unavailable, using session store: {err}");
                self.fallback.set_secret(scope, key, value)
            }
        }
    }

    fn delete_secret(&self, scope: &str, key: &str) -> SolarisResult<()> {
        if let Ok(e) = self.entry(scope, key) {
            let _ = e.delete_credential();
        }
        self.fallback.delete_secret(scope, key)
    }
}
