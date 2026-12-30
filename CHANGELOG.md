# Changelog

All notable changes to **SOLARIS** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-30

### Added
- **Collection & Nested `folder.yaml` Inheritance:** Real outermost-to-innermost resolution of variables, authentication, headers (with duplicate preservation), pre/post scripts, and declarative YAML tests in both single-request execution and the Collection Runner (`resolve_folder_chain` + `merge_inherited_headers`).
- **Saved Response Examples & JSON Diff Comparison:** Save live HTTP responses directly into the request YAML (`examples:`) via **Save Example**, and compare any saved example against the latest response via Rust `diff_json`.
- **Request Builder Upgrades:** Custom HTTP method verbs (`PROPFIND`, `PURGE`, etc.), **Bulk Edit** mode for headers (preserving duplicates and `//` disabled lines), one-click **Copy as cURL**, and native **Browse…** file picker for binary bodies.
- **External Conflict Resolution UX:** Dedicated **Reload from Disk** vs **Overwrite Disk** banner when `FileConflict` protects an externally modified YAML file.
- **Keyboard Navigation:** Added `Ctrl+Tab` / `Ctrl+Shift+Tab` tab cycling.
- **Unified Branding & Screenshots:** Canonical emblem generated from `scripts/generate_brand_assets.py` across UI, Windows ICO, docs, and 1280×640 GitHub social preview, plus real Dark/YAML/Light screenshots in `README.md`.

### Fixed
- **In-Flight Request Cancellation:** Fixed `cancelActiveTab()` to track `activeRequestId` while a request is sending (previously read `tab.response.requestId`, which was `null` in-flight).
- **File Watcher Cleanup:** Wired `cmd_unwatch_collection` when closing a collection from the workspace.
- **UI Polish:** Single-line command search button and clean compact HTTP badges (`DEL`, `OPT`, `PTCH`).

## [0.1.0] - 2026-12-30

### Added
- **Architecture:** Pure Rust core engine (`solaris-core`) + Tauri 2 desktop shell + React 19 / TypeScript / Vite / Tailwind CSS / CodeMirror 6 frontend.
- **YAML-Native Storage (`formatVersion: "1"`):**
  - Lossless comment-preserving round-trip YAML editing powered by `oneyaml` (YAML 1.2, `#![forbid(unsafe_code)]`, `Limits::untrusted()`).
  - Schema-aware validation with line/column diagnostics, duplicate key detection, unknown-field warnings, and deterministic formatting.
  - Git-friendly collection layout with atomic writes, SHA-256 external-edit conflict detection, path traversal protection, and `.gitignore` generation.
  - Public JSON Schemas (`schemas/`) and sample collection (`examples/petstore-api/`).
- **Rust HTTP Engine (`reqwest` + `rustls`):**
  - GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS, TRACE, and custom HTTP methods.
  - Repeated-header preservation, query parameter builder, JSON/XML/Text/HTML/JS/Raw/Form/Multipart/Binary/GraphQL bodies.
  - Cancellation tokens, configurable timeouts, redirect tracking, TLS verification enabled by default, custom CA/mTLS, HTTP/HTTPS/SOCKS5 proxies, streaming response size cap.
- **Authentication & Secret Protection:**
  - None, Basic, Bearer, API Key, Digest (MD5/SHA-256), OAuth 2.0 (Client Credentials, Authorization Code + PKCE S256, token refresh), Custom Headers, and reusable Auth Profiles with collection/folder/request inheritance.
  - OS-backed secret storage (`keyring` / Windows Credential Manager) with redacted previews and logs.
- **Environments & Variables:** 7-layer variable precedence (`global < collection < folder < environment < request < local < script`), nested expansion, dynamic variables (`$uuid`, `$timestamp`, etc.), and missing-variable detection.
- **Local SQLite Storage (`rusqlite` bundled):** Request history with retention & sensitive-data exclusion, workspaces, cookies manager, persistent settings.
- **Scripting & Testing:** Embedded QuickJS-NG sandbox (`rquickjs`) with memory/time limits and Postman-compatible `pm.test`/`pm.expect`/`pm.response`/`pm.environment` API, plus declarative YAML `tests:`.
- **Import / Export:** Postman Collection v2.1, Postman Environments, Bruno `.bru`, OpenAPI 3.x / Swagger 2.0, cURL import & export, OpenAPI export.
- **Protocols & Utilities:** GraphQL client with schema introspection, async WebSocket client (`tokio-tungstenite`), collection runner, and local developer toolbox (JSON format/minify/diff/JSONPath, JWT decode & HS256/384/512 verify, Base64, URL, UUID, Timestamp, Hashes, Regex).
- **UI/UX:** Restrained dark & light themes, SOLARIS branding & Windows icon, resizable 3-pane workspace, multi-tab request editor, CodeMirror 6 editors, sandboxed HTML preview, command palette (`Ctrl+Shift+P`), global search (`Ctrl+Shift+F`), customizable keyboard shortcuts.
- **CI/CD & Packaging:** GitHub Actions workflows for Rust/Frontend checks, security audits, Windows x64 NSIS installer, MSI installer, portable ZIP, and SHA-256 checksums.
