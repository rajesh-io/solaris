# SOLARIS Architecture & Dependency Decision Report

**Status:** Phase 0 Complete  
**Target Platform:** Windows 11 x64 / Windows 10 x64 (core engine cross-platform)  
**License:** Apache-2.0

## 1. Architectural Overview

SOLARIS uses a **two-tier Rust workspace** wrapped by a **Tauri 2** desktop shell:

1. **`crates/solaris-core`** (Pure Rust library, zero GUI/Tauri dependencies)
   - Houses the HTTP engine, YAML-native CST round-trip parser/editor, collection filesystem manager, layered variable resolver, authentication engines, SQLite local storage, sandboxed JavaScript runtime, declarative test runner, import/export converters, GraphQL/WebSocket clients, and local developer toolbox.
   - Independently testable via `cargo test` on Linux, Windows, and macOS CI without WebKit or display servers.

2. **`src-tauri`** (Tauri 2 desktop shell)
   - Thin, strictly typed IPC command layer bridging the React UI to `solaris-core`.
   - Manages OS-native integrations: Windows Credential Manager / DPAPI via `keyring`, native file dialogs (`tauri-plugin-dialog`), filesystem watching (`notify`), window lifecycle, and strict least-privilege Tauri capability permissions.

3. **`src/`** (React 19 + TypeScript + Vite + Tailwind CSS + CodeMirror 6)
   - Presentation, editing, keyboard navigation, workspace tabs, resizable panels, theming, and transient UI state.
   - **Strict architectural boundary:** Browser `fetch` is never used as the HTTP request engine. Every API call, file read/write, variable resolution, script execution, and secret operation executes in Rust.

```text
React / TypeScript UI (CodeMirror 6, Radix UI, Lucide)
            │
            ▼  Tauri 2 Typed IPC Commands & Events (Least-Privilege Capabilities)
      src-tauri (AppState, OS Keyring/DPAPI, Notify File Watcher, Dialogs)
            │
            ▼
      solaris-core (Pure Rust)
       ├── yaml/          (oneyaml 1.4 lossless CST round-trip + schema v1 validation)
       ├── collections/   (atomic writes, SHA-256 conflict detection, .gitignore)
       ├── variables/     (7-layer precedence, masking, preview)
       ├── http/          (reqwest + rustls, repeated headers, cancel, streaming, cookies)
       ├── auth/          (none, basic, bearer, api_key, digest, oauth2/PKCE, custom, inherit)
       ├── security/      (SecretStore trait, log redaction, path traversal guard)
       ├── storage/       (rusqlite bundled: history, tabs, workspaces, cookies, settings)
       ├── scripting/     (rquickjs QuickJS-NG sandbox + declarative YAML tests)
       ├── importers/     (Postman v2.1, Env, Bruno .bru, OpenAPI 3.x/Swagger 2.0, cURL)
       ├── exporters/     (YAML, Postman JSON, cURL, OpenAPI 3.0, Environment YAML)
       ├── graphql/       (query execution & introspection)
       ├── websocket/     (tokio-tungstenite async WS client)
       └── utils/         (JSON, JWT, Base64, URL, UUID, Timestamp, Hash, Regex)
```

## 2. Dependency Decisions

### 2.1 YAML Engine & Comment Preservation (Critical Decision)

| Candidate | Status (Late 2026) | License | Verdict |
|-----------|-------------------|---------|---------|
| `serde_yaml` | Unmaintained; CVE-2026-155448 | MIT/Apache-2.0 | **Rejected** |
| `serde_yaml_ng` | Depends on unmaintained `unsafe-libyaml` (RUSTSEC-2024-0449) | MIT/Apache-2.0 | **Rejected** |
| `yaml-edit` | Pure Rust rowan CST editor, no integrated Serde | Apache-2.0 | Strong fallback |
| `yaml-rt` | Lossless CST overlay + Serde, Rust 1.96+ | MIT/Apache-2.0 | Strong alternative |
| **`oneyaml` (v1.4.0)** | Pure Rust (`#![forbid(unsafe_code)]`), 402/402 YAML 1.2 conformance, iterative parser, `Limits::untrusted()`, Serde + lossless comment-preserving `Document` in one crate | MIT OR Apache-2.0 | **Selected** |

**Why `oneyaml`?** Both semantic deserialization and lossless comment-preserving editing share the exact same YAML 1.2 parser and interpretation. When the user edits a request URL in the UI, SOLARIS patches only the targeted mapping entry inside the `oneyaml::Document`, keeping comments, key ordering, blank lines, and scalar styles intact. Untrusted-input limits protect against alias expansion (billion laughs), excessive nesting, and resource exhaustion.

### 2.2 Embedded JavaScript Scripting Runtime

| Candidate | Notes | Verdict |
|-----------|-------|---------|
| Boa | Pure Rust, larger binary and slower startup | Considered |
| Deno Core / V8 | Huge binary size (50+ MB overhead) | Rejected |
| **`rquickjs` (v0.15.0)** | Bindings to actively maintained QuickJS-NG, tiny footprint, strict memory cap + interrupt-based execution timeout, zero filesystem/network/process access by default | **Selected** |

### 2.3 Code Editor (Frontend)

| Candidate | Notes | Verdict |
|-----------|-------|---------|
| Monaco Editor | ~2.5–4 MB bundle, worker setup complexity, heavier RAM | Alternative |
| **CodeMirror 6** | Modular (~200–400 KB), fast startup, excellent YAML/JSON/JS/HTML/XML syntax highlighting, custom autocomplete (variables & YAML schema), lint gutter with line/column diagnostics, hover tooltips, crisp keyboard UX | **Selected** |

### 2.4 HTTP Client & TLS

- **`reqwest` (rustls backend)** — Pure Rust TLS via `rustls` (no OpenSSL DLL needed on Windows). TLS verification is **enabled by default** (`validateCertificates: true`). Disabling verification is explicit per-collection/per-request and surfaces a prominent UI warning.
- Custom repeated headers are stored as `Vec<HeaderEntry>` (not `HashMap`) so duplicate headers such as multiple `Set-Cookie`, `Accept`, or custom headers are preserved faithfully.
- Request cancellation uses `tokio_util::sync::CancellationToken` mapped per active request ID.

### 2.5 Local Database

- **`rusqlite` with `bundled` feature** — Compiles SQLite statically into the binary so Windows users need zero external DLLs. WAL mode enabled for crash safety and responsive concurrent reads.

### 2.6 Secret Storage

- **`keyring` crate** — On Windows, delegates to Windows Credential Manager / OS-protected secret storage. On Linux, uses Secret Service; on macOS, Keychain.
- Collection YAML files store only `{ secret: true }` markers or `{{secret_var}}` references; secret values are never written to YAML or logs.

### 2.7 Offline-First & Zero Telemetry

- Zero external font requests (uses native Windows 11/10 fonts: `Segoe UI Variable`, `Cascadia Code`, `Consolas` with clean cross-platform fallbacks).
- Zero analytics, telemetry, crash uploaders, or cloud dependencies.
- Zero external APIs used for JSON formatting, JWT decoding, hashing, or any utility.

## 3. Security Architecture Summary

- **Strict Tauri 2 Capabilities:** Only explicitly required commands/plugins enabled; no unrestricted shell execution.
- **YAML Bomb Mitigation:** `oneyaml::Limits::untrusted()` with strict input size cap (10 MiB max per YAML file), depth limit, and alias expansion budget.
- **Path Traversal Protection:** All collection file operations canonicalize and verify that target paths remain strictly inside the active collection root directory.
- **HTML Preview Sandboxing:** Response HTML preview renders inside `<iframe sandbox="">` with no scripts, no same-origin access, and a strict CSP.
- **Script Isolation:** QuickJS-NG runs with capped memory (32 MB), execution timeout (2000 ms), and no I/O globals.
- **Secret Redaction:** Logging middleware and resolved-request previews automatically redact values marked `secret: true` and sensitive headers (`Authorization`, `Cookie`, `X-API-Key`, `Proxy-Authorization`).
