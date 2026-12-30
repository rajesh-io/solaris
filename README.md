<p align="center">
  <img src="docs/assets/social-preview.png" alt="SOLARIS — YAML-Native, Rust-Powered API Client" width="100%" />
</p>

<h1 align="center">SOLARIS</h1>

<p align="center">
  <strong>A Rust-powered, YAML-native, offline-first API development client for Windows.</strong><br/>
  No accounts. No cloud sync. No telemetry. Just clean YAML files you own and version in Git.
</p>

<p align="center">
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-Apache%202.0-E09F3E?style=flat-square" /></a>
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20x64-1b1f27?style=flat-square" />
  <img alt="Engine" src="https://img.shields.io/badge/core-Rust%20%2B%20Tauri%202-1b1f27?style=flat-square" />
  <img alt="Format" src="https://img.shields.io/badge/format-YAML%20v1%20(comment--preserving)-1b1f27?style=flat-square" />
</p>

## Screenshots

<p align="center">
  <img src="docs/assets/screenshot-dark.png" alt="SOLARIS Dark Theme Workspace" width="100%" />
</p>

<table>
  <tr>
    <td width="50%">
      <img src="docs/assets/screenshot-yaml.png" alt="SOLARIS Comment-Preserving YAML Editor & Tests" width="100%" />
      <p align="center"><sub>Comment-Preserving YAML v1 Editor &amp; Test Results</sub></p>
    </td>
    <td width="50%">
      <img src="docs/assets/screenshot-light.png" alt="SOLARIS Light Theme Workspace" width="100%" />
      <p align="center"><sub>Light Theme Workspace</sub></p>
    </td>
  </tr>
</table>

---

## Why SOLARIS?

- **Local-First & Offline-First:** Starts instantly without an internet connection, account, or cloud service.
- **YAML-Native & Comment-Preserving:** Collections, requests, environments, and auth profiles are versioned, human-readable YAML (`formatVersion: "1"`). Powered by [`oneyaml`](https://crates.io/crates/oneyaml) (pure Rust, YAML 1.2, `#![forbid(unsafe_code)]`), edits patch only modified nodes — **user comments, ordering, and spacing stay intact**.
- **Git-Friendly:** Deterministic serialization, atomic writes (temp file + fsync + rename), SHA-256 external-edit conflict detection, `.gitignore` generation, and real-time filesystem watching.
- **Rust-Powered Execution:** Every HTTP request, auth flow, TLS handshake (`rustls`), proxy negotiation, script sandbox (`rquickjs` / QuickJS-NG), and SQLite write (`rusqlite`) executes in Rust — **never browser `fetch`**.
- **Security by Default:** TLS verification is **on by default**, YAML parsing enforces `Limits::untrusted()` against alias bombs, secrets live in Windows Credential Manager (via `keyring`) rather than YAML, JavaScript runs in a memory- and time-capped sandbox, and HTML previews render inside `<iframe sandbox="">`.

## Key Features

| Area | Capabilities |
|------|-------------|
| **HTTP Engine** | GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS, TRACE, custom methods, repeated headers preserved, query params, JSON/XML/Text/HTML/JS/Raw/Form/Multipart/Binary/GraphQL, streaming size limits, cancellation tokens, redirect tracking, HTTP/HTTPS/SOCKS5 proxy, custom CA & mTLS |
| **Response Viewer** | Pretty (CodeMirror 6), Raw, Sandboxed HTML/Image Preview, Headers, Cookies, Tests + console logs, Timing breakdown (TTFB/download), Redacted Resolved Request preview, Copy/Save |
| **YAML Editor** | Live syntax highlighting, CodeMirror 6 autocomplete (schema keys & `{{variables}}`), Rust-powered line/column validation & unknown-field warnings, duplicate key detection, comment-preserving formatting |
| **Auth & Secrets** | None, Basic, Bearer, API Key (header/query), Digest (MD5/SHA-256 RFC 7616), OAuth 2.0 (Client Credentials, Authorization Code + PKCE S256), Custom Headers, reusable Auth Profiles, inheritance, OS keyring secrets |
| **Variables** | 7-layer precedence (`global < collection < folder < environment < request < local < script`), nested expansion, dynamic variables (`$uuid`, `$uuidv7`, `$timestamp`, `$isoTimestamp`, `$randomInt`), missing-variable warnings |
| **Testing & Scripts** | Declarative YAML `tests:` (`status`, `json-path`, `header`, `body-contains`, `body-equals`, `response-time-lt`) + sandboxed QuickJS-NG JS (`pm.test`, `pm.expect`, `pm.response`, `pm.environment`, `console`) |
| **Protocols & Tools** | GraphQL (+ introspection query), async WebSockets (`tokio-tungstenite`), Collection Runner, persistent Cookie Manager, SQLite Request History |
| **Import / Export** | cURL, Postman Collection v2.1, Postman Environments, OpenAPI 3.x / Swagger 2.0, Bruno `.bru` (with explicit warnings for unsupported features) |
| **Local Toolbox** | JSON format/minify/diff/JSONPath, JWT decode & HS256/384/512 verify (never misreports unverified tokens as verified), Base64, URL encode/decode, UUID v4/v7, Timestamp converter, MD5/SHA-1/SHA-256/SHA-512, Regex tester |
| **Desktop UX** | Restrained dark & light themes, customizable accent, resizable 3-pane workspace, draggable tabs, drag-and-drop folders, Command Palette (`Ctrl+Shift+P`), Global Search (`Ctrl+Shift+F`), customizable shortcuts |

## Native YAML Request Example

```yaml
formatVersion: "1"

info:
  name: Get Users
  description: Retrieve active users
  tags:
    - users
    - read

request:
  method: GET
  # Fetch users belonging to the active account (comment preserved across UI edits!)
  url: "{{base_url}}/users"
  headers:
    - key: Accept
      value: application/json
      enabled: true
  query:
    - key: page
      value: "1"
      enabled: true
  auth:
    type: inherit
  body:
    type: none

tests:
  - name: Status should be 200
    type: status
    expected: 200
    enabled: true
```

## Installation (Windows 10 / 11 x64)

Download the latest release from **GitHub Releases**:
- `SOLARIS_<version>_x64-setup.exe` — NSIS Installer (Start menu shortcut + clean uninstaller)
- `SOLARIS_<version>_x64_en-US.msi` — MSI Installer
- `SOLARIS_<version>_x64_portable.zip` — Portable archive
- `SHA256SUMS.txt` — Checksums to verify integrity

> **Unsigned build notice:** Early `v0.x` community releases are not yet Authenticode-signed. Windows SmartScreen may display an "Unknown publisher" warning. Verify downloads against `SHA256SUMS.txt` before running. See [docs/release-process.md](docs/release-process.md) for signing setup.

## Building from Source

```bash
# 1. Install frontend dependencies
npm install

# 2. Run Rust core unit & HTTP integration tests
cargo test -p solaris-core

# 3. Verify frontend build & tests
npm run build
npm test

# 4. Run desktop app in development mode
npm run tauri:dev

# 5. Build production Windows installer
npm run tauri:build
```

## Documentation

- [Getting Started](docs/getting-started.md)
- [Installation](docs/installation.md)
- [Architecture & Dependency Decisions](docs/architecture.md)
- [YAML v1 Specification](docs/yaml-specification.md)
- [Collection Format](docs/collection-format.md)
- [Environment Variables](docs/environment-variables.md)
- [Authentication & Secrets](docs/authentication.md)
- [Scripting & Assertions](docs/scripting.md)
- [Importing & Exporting](docs/importing-exporting.md)
- [Security Architecture](docs/security.md)
- [Privacy Policy](docs/privacy.md)
- [Building from Source](docs/building-from-source.md)
- [Troubleshooting](docs/troubleshooting.md)
- [Release Process](docs/release-process.md)

## License

Licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
