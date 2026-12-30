# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| 0.1.x   | Yes       |

## Reporting a Vulnerability

Please **do not** open public issues for security vulnerabilities. Report them privately using GitHub Security Advisories (`Security -> Advisories -> Report a vulnerability`) or by contacting the maintainers privately.

Please include:
- A clear description of the vulnerability and potential impact.
- Reproduction steps or a minimal proof of concept.
- The version of SOLARIS and Windows OS version affected.

We aim to acknowledge reports within 72 hours and provide remediation guidance promptly.

## Security Design Highlights

- TLS certificate verification is **enabled by default**.
- YAML parsing uses `oneyaml` with `Limits::untrusted()` and `#![forbid(unsafe_code)]`.
- JavaScript pre-request/post-response scripts execute inside an isolated QuickJS-NG sandbox with capped memory (32 MB) and timeout (2000 ms), with zero filesystem/network/process APIs.
- Untrusted HTML responses preview inside `<iframe sandbox="">` with no script execution or same-origin access.
- Secrets are stored in Windows Credential Manager via `keyring` and are never written to YAML or logs.
- All collection file operations enforce canonical path traversal checks.
