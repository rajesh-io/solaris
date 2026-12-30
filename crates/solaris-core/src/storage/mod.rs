use crate::error::{SolarisError, SolarisResult};
use crate::models::{AppSettings, CookieRecord, HistoryEntry, WorkspaceRecord};
use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Thread-safe local SQLite database for history, workspaces, open tabs, cookies, and settings.
#[derive(Clone)]
pub struct LocalStorage {
    conn: Arc<Mutex<Connection>>,
}

impl LocalStorage {
    pub fn open(path: &Path) -> SolarisResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| SolarisError::Io {
                path: parent.display().to_string(),
                message: e.to_string(),
            })?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;",
        )?;
        let storage = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        storage.migrate()?;
        Ok(storage)
    }

    pub fn open_in_memory() -> SolarisResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;
        let storage = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        storage.migrate()?;
        Ok(storage)
    }

    fn migrate(&self) -> SolarisResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS workspaces (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                collection_paths_json TEXT NOT NULL DEFAULT '[]',
                active_collection_root TEXT,
                active_environment TEXT,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS history (
                id TEXT PRIMARY KEY,
                workspace_id TEXT,
                collection_root TEXT,
                request_path TEXT,
                method TEXT NOT NULL,
                url TEXT NOT NULL,
                status INTEGER,
                status_text TEXT,
                duration_ms INTEGER NOT NULL,
                size_bytes INTEGER NOT NULL,
                timestamp INTEGER NOT NULL,
                request_headers_json TEXT NOT NULL DEFAULT '[]',
                request_body TEXT,
                response_headers_json TEXT NOT NULL DEFAULT '[]',
                response_body TEXT,
                error TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_history_timestamp ON history(timestamp DESC);
            CREATE INDEX IF NOT EXISTS idx_history_method ON history(method);

            CREATE TABLE IF NOT EXISTS cookies (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                value TEXT NOT NULL,
                domain TEXT NOT NULL,
                path TEXT NOT NULL DEFAULT '/',
                expires INTEGER,
                http_only INTEGER NOT NULL DEFAULT 0,
                secure INTEGER NOT NULL DEFAULT 0,
                same_site TEXT,
                UNIQUE(name, domain, path)
            );
            "#,
        )?;
        Ok(())
    }

    // ---- Settings ----

    pub fn get_settings(&self) -> SolarisResult<AppSettings> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> SolarisResult<()> {
        let json = serde_json::to_string(settings)?;
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn get_kv(&self, key: &str) -> SolarisResult<Option<String>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        let val = conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?;
        Ok(val)
    }

    pub fn set_kv(&self, key: &str, value: &str) -> SolarisResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---- Workspaces ----

    pub fn list_workspaces(&self) -> SolarisResult<Vec<WorkspaceRecord>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        let mut stmt = conn.prepare(
            "SELECT id, name, description, collection_paths_json, active_collection_root, active_environment, updated_at
             FROM workspaces ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let paths_json: String = row.get(3)?;
            let collection_paths: Vec<String> =
                serde_json::from_str(&paths_json).unwrap_or_default();
            Ok(WorkspaceRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                collection_paths,
                active_collection_root: row.get(4)?,
                active_environment: row.get(5)?,
                updated_at: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn upsert_workspace(&self, ws: &WorkspaceRecord) -> SolarisResult<()> {
        let paths_json = serde_json::to_string(&ws.collection_paths)?;
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        conn.execute(
            "INSERT INTO workspaces (id, name, description, collection_paths_json, active_collection_root, active_environment, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                collection_paths_json = excluded.collection_paths_json,
                active_collection_root = excluded.active_collection_root,
                active_environment = excluded.active_environment,
                updated_at = excluded.updated_at",
            params![
                ws.id,
                ws.name,
                ws.description,
                paths_json,
                ws.active_collection_root,
                ws.active_environment,
                ws.updated_at
            ],
        )?;
        Ok(())
    }

    pub fn delete_workspace(&self, id: &str) -> SolarisResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        conn.execute("DELETE FROM workspaces WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ---- History ----

    pub fn record_history(
        &self,
        entry: &HistoryEntry,
        retention_days: u32,
        max_entries: u32,
    ) -> SolarisResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        conn.execute(
            "INSERT INTO history (
                id, workspace_id, collection_root, request_path, method, url,
                status, status_text, duration_ms, size_bytes, timestamp,
                request_headers_json, request_body, response_headers_json, response_body, error
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                entry.id,
                entry.workspace_id,
                entry.collection_root,
                entry.request_path,
                entry.method,
                entry.url,
                entry.status.map(|s| s as i64),
                entry.status_text,
                entry.duration_ms as i64,
                entry.size_bytes as i64,
                entry.timestamp,
                entry.request_headers_json,
                entry.request_body,
                entry.response_headers_json,
                entry.response_body,
                entry.error
            ],
        )?;

        if retention_days > 0 {
            let cutoff = Utc::now().timestamp() - (retention_days as i64 * 86_400);
            conn.execute("DELETE FROM history WHERE timestamp < ?1", params![cutoff])?;
        }
        if max_entries > 0 {
            conn.execute(
                "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY timestamp DESC LIMIT ?1)",
                params![max_entries as i64],
            )?;
        }
        Ok(())
    }

    pub fn list_history(
        &self,
        search: Option<&str>,
        method: Option<&str>,
        limit: usize,
    ) -> SolarisResult<Vec<HistoryEntry>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        let mut sql = String::from(
            "SELECT id, workspace_id, collection_root, request_path, method, url,
                    status, status_text, duration_ms, size_bytes, timestamp,
                    request_headers_json, request_body, response_headers_json, response_body, error
             FROM history WHERE 1=1",
        );
        let mut binds: Vec<String> = Vec::new();
        if let Some(s) = search.filter(|v| !v.trim().is_empty()) {
            sql.push_str(" AND (url LIKE ? OR method LIKE ?)");
            let pat = format!("%{}%", s.trim());
            binds.push(pat.clone());
            binds.push(pat);
        }
        if let Some(m) = method.filter(|v| !v.trim().is_empty() && *v != "ALL") {
            sql.push_str(" AND UPPER(method) = UPPER(?)");
            binds.push(m.trim().to_string());
        }
        sql.push_str(&format!(
            " ORDER BY timestamp DESC LIMIT {}",
            limit.min(2000)
        ));

        let mut stmt = conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> =
            binds.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        let rows = stmt.query_map(param_refs.as_slice(), |row| {
            Ok(HistoryEntry {
                id: row.get(0)?,
                workspace_id: row.get(1)?,
                collection_root: row.get(2)?,
                request_path: row.get(3)?,
                method: row.get(4)?,
                url: row.get(5)?,
                status: row.get::<_, Option<i64>>(6)?.map(|v| v as u16),
                status_text: row.get(7)?,
                duration_ms: row.get::<_, i64>(8)? as u64,
                size_bytes: row.get::<_, i64>(9)? as usize,
                timestamp: row.get(10)?,
                request_headers_json: row.get(11)?,
                request_body: row.get(12)?,
                response_headers_json: row.get(13)?,
                response_body: row.get(14)?,
                error: row.get(15)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn clear_history(&self) -> SolarisResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        conn.execute("DELETE FROM history", [])?;
        Ok(())
    }

    pub fn delete_history_entry(&self, id: &str) -> SolarisResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        conn.execute("DELETE FROM history WHERE id = ?1", params![id])?;
        Ok(())
    }

    // ---- Cookies ----

    pub fn list_cookies(&self, domain_filter: Option<&str>) -> SolarisResult<Vec<CookieRecord>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        let (sql, filter_pat) = match domain_filter.filter(|d| !d.trim().is_empty()) {
            Some(d) => (
                "SELECT id, name, value, domain, path, expires, http_only, secure, same_site FROM cookies WHERE domain LIKE ?1 ORDER BY domain, name",
                Some(format!("%{}%", d.trim())),
            ),
            None => (
                "SELECT id, name, value, domain, path, expires, http_only, secure, same_site FROM cookies ORDER BY domain, name",
                None,
            ),
        };
        let mut stmt = conn.prepare(sql)?;
        let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<CookieRecord> {
            Ok(CookieRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                value: row.get(2)?,
                domain: row.get(3)?,
                path: row.get(4)?,
                expires: row.get(5)?,
                http_only: row.get::<_, i64>(6)? != 0,
                secure: row.get::<_, i64>(7)? != 0,
                same_site: row.get(8)?,
            })
        };
        let mut out = Vec::new();
        if let Some(pat) = filter_pat {
            for r in stmt.query_map(params![pat], map_row)? {
                out.push(r?);
            }
        } else {
            for r in stmt.query_map([], map_row)? {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn upsert_cookie(&self, c: &CookieRecord) -> SolarisResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        conn.execute(
            "INSERT INTO cookies (id, name, value, domain, path, expires, http_only, secure, same_site)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(name, domain, path) DO UPDATE SET
                value = excluded.value,
                expires = excluded.expires,
                http_only = excluded.http_only,
                secure = excluded.secure,
                same_site = excluded.same_site",
            params![
                c.id,
                c.name,
                c.value,
                c.domain,
                c.path,
                c.expires,
                if c.http_only { 1 } else { 0 },
                if c.secure { 1 } else { 0 },
                c.same_site
            ],
        )?;
        Ok(())
    }

    pub fn delete_cookie(&self, id: &str) -> SolarisResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        conn.execute("DELETE FROM cookies WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_cookies(&self) -> SolarisResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SolarisError::Database("Storage lock poisoned".into()))?;
        conn.execute("DELETE FROM cookies", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_settings_history_and_cookies() {
        let store = LocalStorage::open_in_memory().unwrap();
        let mut settings = store.get_settings().unwrap();
        settings.theme = "light".into();
        store.save_settings(&settings).unwrap();
        assert_eq!(store.get_settings().unwrap().theme, "light");

        store
            .record_history(
                &HistoryEntry {
                    id: "h1".into(),
                    workspace_id: None,
                    collection_root: None,
                    request_path: None,
                    method: "GET".into(),
                    url: "https://example.com/users".into(),
                    status: Some(200),
                    status_text: Some("OK".into()),
                    duration_ms: 42,
                    size_bytes: 128,
                    timestamp: Utc::now().timestamp(),
                    request_headers_json: "[]".into(),
                    request_body: None,
                    response_headers_json: "[]".into(),
                    response_body: Some("[]".into()),
                    error: None,
                },
                30,
                100,
            )
            .unwrap();
        assert_eq!(
            store
                .list_history(Some("users"), Some("GET"), 10)
                .unwrap()
                .len(),
            1
        );
        store.clear_history().unwrap();
        assert!(store.list_history(None, None, 10).unwrap().is_empty());

        store
            .upsert_cookie(&CookieRecord {
                id: "c1".into(),
                name: "sid".into(),
                value: "abc".into(),
                domain: "example.com".into(),
                path: "/".into(),
                expires: None,
                http_only: true,
                secure: true,
                same_site: Some("Lax".into()),
            })
            .unwrap();
        assert_eq!(store.list_cookies(Some("example")).unwrap().len(), 1);
    }
}
