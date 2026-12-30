# Building from Source

## Prerequisites

- **Rust** stable `1.88+`
- **Node.js** `20+` LTS and `npm`
- **Windows 10/11:** Visual Studio C++ Build Tools, WebView2 Runtime, WiX Toolset (for `.msi`), NSIS (bundled by Tauri)
- **Linux (for core tests & dev):** `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libsqlite3-dev`, `libssl-dev`, `patchelf`

## Commands

```bash
npm install
cargo test -p solaris-core       # Pure Rust unit + local HTTP integration tests
cargo check -p solaris           # Full Tauri 2 shell check
npm run build                    # TypeScript check + Vite bundle
npm test                         # Vitest frontend tests
npm run tauri:dev                # Launch desktop app in dev mode
npm run tauri:build              # Build production installer(s)
```
