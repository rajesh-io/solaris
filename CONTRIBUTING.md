# Contributing to SOLARIS

Thank you for your interest in contributing to SOLARIS!

## Development Setup

### Prerequisites
- Rust stable (`1.88+`)
- Node.js (`20+` LTS) and npm
- On Windows 10/11: Microsoft C++ Build Tools & WebView2 Runtime (preinstalled on Windows 11)
- On Linux: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libsqlite3-dev`, `libssl-dev`

### Common Commands

```bash
# Install frontend dependencies
npm install

# Run Rust core tests
cargo test -p solaris-core

# Run Rust clippy & formatting checks
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings

# Run frontend typecheck, tests, and build
npm run build
npm test

# Launch desktop app in dev mode
npm run tauri:dev
```

## Engineering Guidelines
1. Keep HTTP execution, auth, YAML parsing, scripting, and persistence inside `crates/solaris-core` (never browser `fetch`).
2. Never silently destroy YAML comments when editing existing collection files.
3. Never write secrets into plaintext YAML files or logs.
4. Preserve repeated HTTP headers rather than collapsing into a single-value map.
5. Add unit or integration tests for new functionality.
6. Update `docs/` and `CHANGELOG.md` when adding user-facing features or YAML schema fields.

## License
By contributing, you agree that your contributions will be licensed under the Apache License, Version 2.0.
