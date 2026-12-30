# Release Process & Code Signing

## Semantic Versioning

SOLARIS follows SemVer (`v0.1.0`, `v0.2.0`, `v1.0.0`). Pushing a tag matching `v*` triggers `.github/workflows/release.yml`:

1. Validates tag version matches `Cargo.toml`, `package.json`, and `src-tauri/tauri.conf.json`.
2. Builds Windows x64 (`windows-latest` runner):
   - NSIS Installer (`SOLARIS_<ver>_x64-setup.exe`)
   - MSI Installer (`SOLARIS_<ver>_x64_en-US.msi`)
   - Portable ZIP (`SOLARIS_<ver>_x64_portable.zip`)
3. Generates `SHA256SUMS.txt`.
4. Publishes artifacts to GitHub Releases.

## Optional Windows Authenticode Signing

To produce signed releases, add these GitHub Actions secrets (NEVER commit certificates to Git):
- `WINDOWS_CERTIFICATE_BASE64` — Base64-encoded `.pfx` code-signing certificate
- `WINDOWS_CERTIFICATE_PASSWORD` — Certificate password

Unsigned builds succeed gracefully when these secrets are unset, and release notes clearly disclose that artifacts are unsigned.
