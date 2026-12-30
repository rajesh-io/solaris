# Authentication & Secret Storage

Supported authentication schemes:

1. **Inherit** — Resolves from folder → collection.
2. **None** — Sends no authentication.
3. **Basic** — HTTP Basic (`Authorization: Basic ...`).
4. **Bearer** — Token with configurable prefix (default `Bearer`).
5. **API Key** — Added to either an HTTP header or query parameter.
6. **Digest (RFC 7616)** — Automatic 401 challenge-response supporting MD5 and SHA-256.
7. **OAuth 2.0 / PKCE** — Client Credentials, Authorization Code, and Authorization Code + PKCE (`S256`) via external system browser.
8. **Custom Headers** — Arbitrary templated headers.
9. **Reusable Auth Profiles** — Defined once in `auth/<profile>.yaml` and referenced with `type: profile`.

## Secret Protection

- On Windows, secret values are stored in Windows Credential Manager / OS-protected storage via the `keyring` crate.
- Secrets are redacted in the resolved request preview (`••••••••`), history database, and logs.
- Never commit secrets to Git; use `secret: true` markers in YAML.
