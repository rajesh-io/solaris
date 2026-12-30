# Getting Started with SOLARIS

1. Launch **SOLARIS** (works completely offline — no sign-in required).
2. On first run, SOLARIS creates a starter **SOLARIS Demo API** YAML collection in your local data folder (`%LOCALAPPDATA%\SOLARIS\collections\` on Windows).
3. Click any request in the left sidebar, edit the URL/headers/body, and press **`Ctrl+Enter`** to send via Rust `reqwest` + `rustls`.
4. Click the **YAML** sub-tab to inspect or edit the underlying comment-preserving YAML file with live validation diagnostics.
5. Open any collection folder in **VS Code** or commit it with **Git** — SOLARIS watches the filesystem and notifies you whenever external edits occur.

## Essential Keyboard Shortcuts

| Action | Shortcut |
|--------|----------|
| Send request | `Ctrl + Enter` |
| Save request | `Ctrl + S` |
| New request tab | `Ctrl + N` |
| Close tab | `Ctrl + W` |
| Reopen closed tab | `Ctrl + Shift + T` |
| Command palette / search | `Ctrl + Shift + P` / `Ctrl + Shift + F` |
| Toggle left sidebar | `Ctrl + B` |
| Format YAML / JSON | `Shift + Alt + F` |
