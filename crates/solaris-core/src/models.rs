use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const CURRENT_FORMAT_VERSION: &str = "1";
pub const MAX_YAML_BYTES: usize = 10 * 1024 * 1024; // 10 MiB safety limit
pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;
pub const DEFAULT_MAX_REDIRECTS: usize = 10;
pub const DEFAULT_MAX_RESPONSE_BYTES: usize = 50 * 1024 * 1024; // 50 MiB

fn default_format_version() -> String {
    CURRENT_FORMAT_VERSION.to_string()
}

fn default_true() -> bool {
    true
}

fn default_timeout() -> u64 {
    DEFAULT_TIMEOUT_MS
}

fn default_max_redirects() -> usize {
    DEFAULT_MAX_REDIRECTS
}

/// Variable definition inside collections, folders, or environments.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct VariableEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default)]
    pub secret: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Repeated-safe HTTP header entry (preserves duplicates and ordering).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HeaderEntry {
    pub key: String,
    pub value: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Query parameter entry (preserves duplicates and ordering).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QueryParam {
    pub key: String,
    pub value: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Key-value field for form-urlencoded or multipart bodies.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FormField {
    pub key: String,
    #[serde(default)]
    pub value: String,
    #[serde(default = "default_form_field_type")]
    pub field_type: String, // "text" | "file"
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
}

fn default_form_field_type() -> String {
    "text".to_string()
}

/// Request body specification.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum RequestBody {
    #[default]
    None,
    Json {
        #[serde(default)]
        content: String,
    },
    Xml {
        #[serde(default)]
        content: String,
    },
    Text {
        #[serde(default)]
        content: String,
    },
    Html {
        #[serde(default)]
        content: String,
    },
    Javascript {
        #[serde(default)]
        content: String,
    },
    Raw {
        #[serde(default)]
        content: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content_type: Option<String>,
    },
    FormUrlencoded {
        #[serde(default)]
        fields: Vec<FormField>,
    },
    Multipart {
        #[serde(default)]
        fields: Vec<FormField>,
    },
    Binary {
        #[serde(default)]
        file_path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content_type: Option<String>,
    },
    Graphql {
        #[serde(default)]
        query: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        variables: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        operation_name: Option<String>,
    },
}

/// Proxy configuration at global, collection, or request scope.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProxyConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub protocol: String, // "http" | "https" | "socks5"
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bypass: Vec<String>,
}

/// Request and collection execution settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RequestSettings {
    #[serde(default = "default_timeout")]
    pub timeout_ms: u64,
    #[serde(default = "default_true")]
    pub follow_redirects: bool,
    #[serde(default = "default_true")]
    pub validate_certificates: bool,
    #[serde(default = "default_max_redirects")]
    pub max_redirects: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ca_cert_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_cert_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_key_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<ProxyConfig>,
}

impl Default for RequestSettings {
    fn default() -> Self {
        Self {
            timeout_ms: DEFAULT_TIMEOUT_MS,
            follow_redirects: true,
            validate_certificates: true,
            max_redirects: DEFAULT_MAX_REDIRECTS,
            ca_cert_path: None,
            client_cert_path: None,
            client_key_path: None,
            proxy: None,
        }
    }
}

/// Authentication configuration supporting inheritance and all standard schemes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "kebab-case")]
#[derive(Default)]
pub enum AuthConfig {
    #[default]
    Inherit,
    None,
    Basic {
        #[serde(default)]
        username: String,
        #[serde(default)]
        password: String,
    },
    Bearer {
        #[serde(default)]
        token: String,
        #[serde(default = "default_bearer_prefix")]
        prefix: String,
    },
    ApiKey {
        #[serde(default)]
        key: String,
        #[serde(default)]
        value: String,
        #[serde(default = "default_api_key_in")]
        add_to: String, // "header" | "query"
    },
    Digest {
        #[serde(default)]
        username: String,
        #[serde(default)]
        password: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        realm: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        algorithm: Option<String>,
    },
    Oauth2 {
        #[serde(default = "default_grant_type")]
        grant_type: String, // "client_credentials" | "authorization_code" | "authorization_code_pkce" | "password"
        #[serde(default, skip_serializing_if = "Option::is_none")]
        auth_url: Option<String>,
        #[serde(default)]
        token_url: String,
        #[serde(default)]
        client_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        client_secret: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        redirect_uri: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<String>,
        #[serde(default)]
        use_pkce: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        access_token: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        refresh_token: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expires_at: Option<i64>,
    },
    CustomHeader {
        #[serde(default)]
        headers: Vec<HeaderEntry>,
    },
    Profile {
        name: String,
    },
}

fn default_bearer_prefix() -> String {
    "Bearer".to_string()
}

fn default_api_key_in() -> String {
    "header".to_string()
}

fn default_grant_type() -> String {
    "client_credentials".to_string()
}

/// Declarative YAML test assertion.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TestAssertion {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String, // "status" | "header" | "json-path" | "body-contains" | "body-equals" | "response-time-lt"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub expected: serde_json::Value,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

/// Scripts attached to a request, folder, or collection.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScriptsConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_request: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_response: Option<String>,
}

/// Metadata block shared by collections and requests.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct InfoBlock {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

/// Folder reference entry in `collection.yaml`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FolderRef {
    pub name: String,
    pub path: String,
}

/// Collection-level `collection.yaml` schema (v1).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CollectionFile {
    #[serde(default = "default_format_version")]
    pub format_version: String,
    pub info: InfoBlock,
    #[serde(default)]
    pub settings: RequestSettings,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, VariableEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<AuthConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<HeaderEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scripts: Option<ScriptsConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<TestAssertion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub environments: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<FolderRef>,
}

/// Folder-level `folder.yaml` optional metadata schema (v1).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FolderConfig {
    #[serde(default = "default_format_version")]
    pub format_version: String,
    pub info: InfoBlock,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, VariableEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<AuthConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<HeaderEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scripts: Option<ScriptsConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<TestAssertion>,
}

/// HTTP request definition block inside a request YAML file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RequestDefinition {
    pub method: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<HeaderEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub query: Vec<QueryParam>,
    #[serde(default)]
    pub auth: AuthConfig,
    #[serde(default)]
    pub body: RequestBody,
}

/// Saved example response stored inline or under `examples/`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedExample {
    pub name: String,
    pub status: u16,
    #[serde(default)]
    pub status_text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<HeaderEntry>,
    #[serde(default)]
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
}

/// Individual request YAML file schema (v1).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RequestFile {
    #[serde(default = "default_format_version")]
    pub format_version: String,
    pub info: InfoBlock,
    pub request: RequestDefinition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<RequestSettings>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, VariableEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scripts: Option<ScriptsConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<TestAssertion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<SavedExample>,
}

/// Environment YAML file schema (v1).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentFile {
    #[serde(default = "default_format_version")]
    pub format_version: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, VariableEntry>,
}

/// Reusable authentication profile YAML file schema (v1).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuthProfileFile {
    #[serde(default = "default_format_version")]
    pub format_version: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub auth: AuthConfig,
}

/// In-memory loaded collection node for UI tree rendering.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionTreeNode {
    pub id: String,
    pub name: String,
    pub node_type: String, // "collection" | "folder" | "request"
    pub path: String,      // Relative path inside collection
    pub absolute_path: String,
    pub method: Option<String>,
    pub url: Option<String>,
    pub file_hash: Option<String>,
    pub children: Vec<CollectionTreeNode>,
}

/// Summary of a loaded collection returned to the frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedCollection {
    pub id: String,
    pub root_path: String,
    pub config: CollectionFile,
    pub raw_yaml: String,
    pub file_hash: String,
    pub tree: Vec<CollectionTreeNode>,
    pub environments: Vec<LoadedEnvironment>,
    pub auth_profiles: Vec<LoadedAuthProfile>,
    pub requests: Vec<LoadedRequestSummary>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedEnvironment {
    pub id: String,
    pub file_path: String,
    pub file_hash: String,
    pub data: EnvironmentFile,
    pub raw_yaml: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedAuthProfile {
    pub id: String,
    pub file_path: String,
    pub file_hash: String,
    pub data: AuthProfileFile,
    pub raw_yaml: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedRequestSummary {
    pub path: String,
    pub absolute_path: String,
    pub name: String,
    pub method: String,
    pub url: String,
    pub tags: Vec<String>,
    pub file_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedRequest {
    pub collection_root: String,
    pub file_path: String,
    pub relative_path: String,
    pub file_hash: String,
    pub data: RequestFile,
    pub raw_yaml: String,
}

/// Detailed response timing breakdown.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResponseTiming {
    pub total_ms: u64,
    pub ttfb_ms: u64,
    pub download_ms: u64,
    pub dns_ms: Option<u64>,
    pub connect_ms: Option<u64>,
    pub tls_ms: Option<u64>,
}

/// Redirect hop recorded during execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedirectHop {
    pub status: u16,
    pub url: String,
    pub location: Option<String>,
}

/// Single test assertion result.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub message: Option<String>,
    pub duration_ms: u64,
}

/// Captured script console entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleEntry {
    pub level: String, // "log" | "warn" | "error" | "info"
    pub message: String,
}

/// Full HTTP response returned by the Rust engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpResponse {
    pub request_id: String,
    pub status: u16,
    pub status_text: String,
    pub version: String,
    pub headers: Vec<HeaderEntry>,
    pub cookies: Vec<CookieRecord>,
    pub content_type: Option<String>,
    pub size_bytes: usize,
    pub body_text: Option<String>,
    pub body_base64: Option<String>,
    pub is_binary: bool,
    pub truncated: bool,
    pub effective_url: String,
    pub redirects: Vec<RedirectHop>,
    pub timing: ResponseTiming,
    pub resolved_request: ResolvedRequestPreview,
    pub test_results: Vec<TestResult>,
    pub console_logs: Vec<ConsoleEntry>,
    pub env_updates: BTreeMap<String, Option<String>>,
    pub tls_warning: Option<String>,
}

/// Redacted preview of the actually transmitted request.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedRequestPreview {
    pub method: String,
    pub url: String,
    pub headers: Vec<HeaderEntry>,
    pub body_preview: Option<String>,
    pub missing_variables: Vec<String>,
}

/// Request history entry stored in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub workspace_id: Option<String>,
    pub collection_root: Option<String>,
    pub request_path: Option<String>,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub status_text: Option<String>,
    pub duration_ms: u64,
    pub size_bytes: usize,
    pub timestamp: i64,
    pub request_headers_json: String,
    pub request_body: Option<String>,
    pub response_headers_json: String,
    pub response_body: Option<String>,
    pub error: Option<String>,
}

/// Cookie entry persisted in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CookieRecord {
    pub id: String,
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub expires: Option<i64>,
    pub http_only: bool,
    pub secure: bool,
    pub same_site: Option<String>,
}

/// Workspace entry persisted in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRecord {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub collection_paths: Vec<String>,
    pub active_collection_root: Option<String>,
    pub active_environment: Option<String>,
    pub updated_at: i64,
}

/// Application settings persisted locally in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String, // "dark" | "light" | "system"
    pub accent_color: String,
    pub editor_font: String,
    pub editor_font_size: u16,
    pub editor_line_numbers: bool,
    pub editor_word_wrap: bool,
    pub editor_tab_size: u8,
    pub editor_autocomplete: bool,
    pub autosave: bool,
    pub default_timeout_ms: u64,
    pub follow_redirects: bool,
    pub validate_certificates: bool,
    pub max_redirects: usize,
    pub max_response_bytes: usize,
    pub global_proxy: ProxyConfig,
    pub default_headers: Vec<HeaderEntry>,
    pub history_retention_days: u32,
    pub history_max_entries: u32,
    pub history_exclude_sensitive: bool,
    pub history_save_response_body: bool,
    pub default_collection_dir: Option<String>,
    pub update_checks_enabled: bool,
    pub telemetry_enabled: bool,
    pub shortcuts: BTreeMap<String, String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        let mut shortcuts = BTreeMap::new();
        shortcuts.insert("sendRequest".into(), "Ctrl+Enter".into());
        shortcuts.insert("newRequest".into(), "Ctrl+N".into());
        shortcuts.insert("saveRequest".into(), "Ctrl+S".into());
        shortcuts.insert("newCollection".into(), "Ctrl+Shift+N".into());
        shortcuts.insert("search".into(), "Ctrl+Shift+F".into());
        shortcuts.insert("commandPalette".into(), "Ctrl+Shift+P".into());
        shortcuts.insert("closeTab".into(), "Ctrl+W".into());
        shortcuts.insert("reopenTab".into(), "Ctrl+Shift+T".into());
        shortcuts.insert("switchTab".into(), "Ctrl+Tab".into());
        shortcuts.insert("toggleSidebar".into(), "Ctrl+B".into());
        shortcuts.insert("formatDocument".into(), "Shift+Alt+F".into());

        Self {
            theme: "dark".into(),
            accent_color: "#E09F3E".into(),
            editor_font: "Cascadia Code, JetBrains Mono, Consolas, monospace".into(),
            editor_font_size: 13,
            editor_line_numbers: true,
            editor_word_wrap: true,
            editor_tab_size: 2,
            editor_autocomplete: true,
            autosave: false,
            default_timeout_ms: DEFAULT_TIMEOUT_MS,
            follow_redirects: true,
            validate_certificates: true,
            max_redirects: DEFAULT_MAX_REDIRECTS,
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            global_proxy: ProxyConfig::default(),
            default_headers: vec![HeaderEntry {
                key: "Accept".into(),
                value: "*/*".into(),
                enabled: true,
                description: None,
            }],
            history_retention_days: 30,
            history_max_entries: 1000,
            history_exclude_sensitive: true,
            history_save_response_body: true,
            default_collection_dir: None,
            update_checks_enabled: false,
            telemetry_enabled: false,
            shortcuts,
        }
    }
}

/// Report returned by import operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub format: String,
    pub collection_name: String,
    pub requests_imported: usize,
    pub folders_created: usize,
    pub environments_imported: usize,
    pub warnings: Vec<String>,
    pub output_path: String,
}

/// Result of running a batch / collection runner execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunnerItemResult {
    pub request_path: String,
    pub request_name: String,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub duration_ms: u64,
    pub size_bytes: usize,
    pub test_results: Vec<TestResult>,
    pub passed: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionRunReport {
    pub collection_name: String,
    pub environment: Option<String>,
    pub total_requests: usize,
    pub passed_requests: usize,
    pub failed_requests: usize,
    pub total_tests: usize,
    pub passed_tests: usize,
    pub failed_tests: usize,
    pub total_duration_ms: u64,
    pub items: Vec<RunnerItemResult>,
}
