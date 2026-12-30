use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionChangedEvent {
    pub collection_root: String,
    pub paths: Vec<String>,
    pub kind: String,
}

#[derive(Clone, Default)]
pub struct CollectionWatcher {
    watchers: Arc<Mutex<HashMap<String, RecommendedWatcher>>>,
}

impl CollectionWatcher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn watch(&self, app: AppHandle, collection_root: String) {
        let mut map = match self.watchers.lock() {
            Ok(m) => m,
            Err(_) => return,
        };
        if map.contains_key(&collection_root) {
            return;
        }
        let path = Path::new(&collection_root);
        if !path.is_dir() {
            return;
        }

        let root_clone = collection_root.clone();
        let watcher_res = RecommendedWatcher::new(
            move |res: Result<Event, notify::Error>| {
                if let Ok(event) = res {
                    let yaml_paths: Vec<String> = event
                        .paths
                        .iter()
                        .filter(|p| {
                            matches!(
                                p.extension().and_then(|e| e.to_str()),
                                Some("yaml") | Some("yml")
                            )
                        })
                        .map(|p| p.display().to_string())
                        .collect();
                    if !yaml_paths.is_empty() {
                        let _ = app.emit(
                            "solaris://collection-changed",
                            CollectionChangedEvent {
                                collection_root: root_clone.clone(),
                                paths: yaml_paths,
                                kind: format!("{:?}", event.kind),
                            },
                        );
                    }
                }
            },
            Config::default(),
        );

        if let Ok(mut watcher) = watcher_res {
            if watcher.watch(path, RecursiveMode::Recursive).is_ok() {
                map.insert(collection_root, watcher);
            }
        }
    }

    #[allow(dead_code)]
    pub fn unwatch(&self, collection_root: &str) {
        if let Ok(mut map) = self.watchers.lock() {
            map.remove(collection_root);
        }
    }
}
