use crate::secrets::OsSecretStore;
use crate::watcher::CollectionWatcher;
use solaris_core::security::SecretStore;
use solaris_core::storage::LocalStorage;
use solaris_core::websocket::WebSocketManager;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

pub struct AppState {
    pub storage: LocalStorage,
    pub secrets: Arc<dyn SecretStore>,
    pub cancel_tokens: Mutex<HashMap<String, CancellationToken>>,
    pub ws_manager: WebSocketManager,
    pub watcher: CollectionWatcher,
    pub data_dir: PathBuf,
}

impl AppState {
    pub fn init() -> anyhow::Result<Self> {
        let base_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("SOLARIS");
        std::fs::create_dir_all(&base_dir)?;
        let db_path = base_dir.join("solaris.db");
        let storage = LocalStorage::open(&db_path)?;

        // Seed default sample collection directory on first run if none exist
        let collections_dir = base_dir.join("collections");
        std::fs::create_dir_all(&collections_dir)?;

        Ok(Self {
            storage,
            secrets: Arc::new(OsSecretStore::new("dev.solaris.api-client")),
            cancel_tokens: Mutex::new(HashMap::new()),
            ws_manager: WebSocketManager::new(),
            watcher: CollectionWatcher::new(),
            data_dir: base_dir,
        })
    }

    pub fn register_cancel(&self, request_id: &str) -> CancellationToken {
        let token = CancellationToken::new();
        if let Ok(mut map) = self.cancel_tokens.lock() {
            map.insert(request_id.to_string(), token.clone());
        }
        token
    }

    pub fn cancel_request(&self, request_id: &str) -> bool {
        if let Ok(mut map) = self.cancel_tokens.lock() {
            if let Some(tok) = map.remove(request_id) {
                tok.cancel();
                return true;
            }
        }
        false
    }

    pub fn clear_cancel(&self, request_id: &str) {
        if let Ok(mut map) = self.cancel_tokens.lock() {
            map.remove(request_id);
        }
    }
}
