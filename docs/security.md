# Security Architecture

SOLARIS treats security as a core architectural property:

1. **TLS Verification On by Default:** `validateCertificates: true`. Disabling TLS verification displays a prominent warning banner in both the request bar and response viewer.
2. **YAML Resource Limits:** Parsing uses `oneyaml` (`#![forbid(unsafe_code)]`) with `Limits::untrusted()` and a 10 MiB file cap, rejecting alias bombs (billion laughs) and deeply nested payloads.
3. **Path Traversal Protection:** Every collection file operation passes through `safe_join`, rejecting `..`, absolute paths, Windows drive escapes, and symlinks leaving the collection root.
4. **Atomic Writes & Conflict Detection:** Files are written via temp file + `fsync` + atomic rename. SHA-256 hashes detect external edits and block stale overwrites (`FileConflict`).
5. **Sandboxed JavaScript:** QuickJS-NG (`rquickjs`) runs with a 32 MiB memory cap, 1 MiB stack limit, 2000 ms interrupt-based timeout, and zero filesystem/network/process globals.
6. **Sandboxed HTML Preview:** Untrusted HTML responses render in `<iframe sandbox="">` with scripts and same-origin access disabled.
7. **Secret Protection:** Secrets marked `secret: true` live in Windows Credential Manager (via `keyring`), never plaintext YAML. Sensitive headers (`Authorization`, `Cookie`, `X-API-Key`, etc.) are automatically redacted in previews, logs, and history.
8. **Least-Privilege Tauri 2 Capabilities:** Only explicitly needed window, dialog, clipboard, and external URL opener permissions are granted (`src-tauri/capabilities/default.json`).
