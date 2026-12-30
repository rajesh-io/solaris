use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Structured YAML diagnostic with optional 1-based line and column positions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct YamlDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Error)]
pub enum SolarisError {
    #[error("YAML error: {0}")]
    Yaml(String),

    #[error("YAML validation failed: {0}")]
    YamlValidation(String),

    #[error("Unsupported YAML format version '{0}'. Supported versions: {1}")]
    UnsupportedFormatVersion(String, String),

    #[error("IO error at '{path}': {message}")]
    Io { path: String, message: String },

    #[error("Path traversal rejected: '{0}' escapes collection root")]
    PathTraversal(String),

    #[error("File conflict detected at '{0}': modified externally since last read")]
    FileConflict(String),

    #[error("Collection not found: '{0}'")]
    CollectionNotFound(String),

    #[error("Request not found: '{0}'")]
    RequestNotFound(String),

    #[error("Environment not found: '{0}'")]
    EnvironmentNotFound(String),

    #[error("HTTP error: {0}")]
    Http(String),

    #[error("Request cancelled")]
    Cancelled,

    #[error("Request timed out after {0} ms")]
    Timeout(u64),

    #[error("Invalid URL: {0}")]
    InvalidUrl(String),

    #[error("Response exceeded maximum allowed size of {0} bytes")]
    ResponseTooLarge(usize),

    #[error("Authentication error: {0}")]
    Auth(String),

    #[error("Secret storage error: {0}")]
    Secret(String),

    #[error("Database error: {0}")]
    Database(String),

    #[error("Script error: {0}")]
    Script(String),

    #[error("Script timed out after {0} ms")]
    ScriptTimeout(u64),

    #[error("Import error: {0}")]
    Import(String),

    #[error("Export error: {0}")]
    Export(String),

    #[error("WebSocket error: {0}")]
    WebSocket(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("JSON error: {0}")]
    Json(String),
}

impl From<std::io::Error> for SolarisError {
    fn from(e: std::io::Error) -> Self {
        SolarisError::Io {
            path: String::new(),
            message: e.to_string(),
        }
    }
}

impl From<serde_json::Error> for SolarisError {
    fn from(e: serde_json::Error) -> Self {
        SolarisError::Json(e.to_string())
    }
}

impl From<rusqlite::Error> for SolarisError {
    fn from(e: rusqlite::Error) -> Self {
        SolarisError::Database(e.to_string())
    }
}

impl From<url::ParseError> for SolarisError {
    fn from(e: url::ParseError) -> Self {
        SolarisError::InvalidUrl(e.to_string())
    }
}

impl From<SolarisError> for String {
    fn from(e: SolarisError) -> Self {
        e.to_string()
    }
}

pub type SolarisResult<T> = Result<T, SolarisError>;
