# SOLARIS Development Progress

Persistent log tracking implementation phases, architectural decisions, test results, and remaining work.

## Released Versions
- **v0.1.0 (Published):** Initial public release on GitHub Releases (`SOLARIS_0.1.0_x64-setup.exe`, `.msi`, portable `.zip`, `SHA256SUMS.txt`). Full YAML-native comment-preserving core (`oneyaml`), Rust `reqwest`/`rustls` HTTP engine, QuickJS-NG scripting sandbox, SQLite history/cookies, OS keyring secrets, import/export, GraphQL/WebSockets, local toolbox, dark/light themes, unified brand assets, real screenshots, 14 docs, JSON Schemas, and example collection.
- **v0.2.0 (Shipping):**
  - Full `collection -> folder.yaml -> request` inheritance for variables, auth, headers (with duplicate preservation & inner-overrides-outer precedence), pre/post scripts, and declarative YAML tests in both single execution and Collection Runner.
  - Fixed in-flight request cancellation (`activeRequestId` tracked on `OpenTab`).
  - Wired `cmd_unwatch_collection` when closing a collection.
  - Added dedicated external-edit **Reload from Disk** / **Overwrite Disk** conflict banner.
  - Upgraded `RequestPane`: custom HTTP verbs, **Bulk Edit** headers mode, one-click **Copy as cURL**, and native **Browse…** binary file picker.
  - Upgraded `ResponsePane`: **Save Example** (into request YAML) + **Examples & JSON Diff** comparison view powered by Rust `diff_json`.
  - Added `Ctrl+Tab` / `Ctrl+Shift+Tab` tab cycling.
  - Expanded automated tests (26 Rust tests + 6 Vitest tests).

## Next Candidates (`v0.3.0+`)
- Manual QA checklist on real Windows 10 and Windows 11 machines.
- Bidirectional URL query string ↔ Params table live sync.
- Workspaces switcher UI backed by existing SQLite `workspaces` commands.
- Optional Authenticode signing once a code-signing certificate is configured in GitHub Secrets.
