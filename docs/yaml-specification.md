# SOLARIS YAML Specification (`formatVersion: "1"`)

This document defines the official, versioned, Git-friendly YAML format used natively by **SOLARIS**. Collections are plain directories of UTF-8 YAML 1.2 files editable in any text editor.

JSON Schemas are published under [`schemas/`](../schemas/) for editor autocomplete and CI validation.

## 1. Versioning & Migration Policy

Every SOLARIS YAML document declares a string version:

```yaml
formatVersion: "1"
```

- Minor backward-compatible additions are accepted with warnings for unknown fields.
- Breaking changes will increment the major string (`"2"`) and ship with automatic migration plus a `.bak` backup created before modifying files on disk.
- Documents omitting `formatVersion` trigger a `MISSING_VERSION` warning and can be migrated automatically via `migrate_yaml_to_current`.

## 2. Collection Directory Layout

```text
my-api/
├── collection.yaml
├── .gitignore
├── environments/
│   ├── development.yaml
│   ├── staging.yaml
│   └── production.yaml
├── auth/
│   └── service-account.yaml
├── folders/
│   ├── users/
│   │   ├── get-users.yaml
│   │   └── create-user.yaml
│   └── orders/
│       └── get-orders.yaml
├── scripts/
├── examples/
└── docs/
    └── README.md
```

Simple flat collections (just `collection.yaml` + request YAML files) are also supported.

## 3. `collection.yaml`

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `formatVersion` | string | Yes | Must be `"1"` |
| `info.name` | string | Yes | Display name |
| `info.description` | string | No | Markdown description |
| `info.version` | string | No | API version string |
| `info.tags` | string[] | No | Collection tags |
| `settings` | `RequestSettings` | No | Default timeout, redirects, TLS, proxy |
| `variables` | map<string, `VariableEntry`> | No | Collection-scoped variables |
| `auth` | `AuthConfig` | No | Default auth inherited by requests |
| `headers` | `HeaderEntry[]` | No | Default headers |
| `scripts` | `ScriptsConfig` | No | Collection pre/post scripts |
| `tests` | `TestAssertion[]` | No | Collection-level assertions |
| `environments` | string[] | No | Ordered environment IDs |
| `folders` | `{name, path}[]` | No | Optional explicit folder index |

## 4. Request YAML (`*.yaml`)

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `formatVersion` | string | Yes | `"1"` |
| `info` | `InfoBlock` | Yes | `name`, optional `description`, `tags` |
| `request.method` | string | Yes | `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS`, `TRACE`, or custom |
| `request.url` | string | Yes | Absolute or templated URL (`{{base_url}}/users`) |
| `request.headers` | `HeaderEntry[]` | No | Ordered list (preserves duplicate header names!) |
| `request.query` | `QueryParam[]` | No | Ordered query parameter list |
| `request.auth` | `AuthConfig` | No | Defaults to `{ type: inherit }` |
| `request.body` | `RequestBody` | No | Tagged union (`type`: `none`, `json`, `xml`, `text`, `html`, `javascript`, `raw`, `form-urlencoded`, `multipart`, `binary`, `graphql`) |
| `settings` | `RequestSettings` | No | Per-request overrides |
| `variables` | map | No | Request-scoped variables |
| `scripts` | `{ preRequest, postResponse }` | No | Sandboxed QuickJS-NG scripts |
| `tests` | `TestAssertion[]` | No | Declarative assertions |
| `examples` | `SavedExample[]` | No | Saved example responses |

## 5. Environment YAML (`environments/*.yaml`)

```yaml
formatVersion: "1"
name: Development
variables:
  base_url:
    value: http://localhost:8080
    secret: false
    enabled: true
  api_token:
    secret: true
    enabled: true
```

> **Security rule:** Variables marked `secret: true` must omit `value` in YAML. SOLARIS resolves them from OS secure storage (Windows Credential Manager) and emits a `SECRET_VALUE_IN_YAML` warning if a plaintext value is present.

## 6. Auth Profile YAML (`auth/*.yaml`)

```yaml
formatVersion: "1"
name: Service Account
description: Reusable Bearer auth profile
auth:
  type: bearer
  token: "{{api_token}}"
  prefix: Bearer
```

## 7. Comment Preservation Contract

SOLARIS uses `oneyaml` (lossless CST + Serde sharing one YAML 1.2 parser). When modifying a request, environment, or collection through the UI, only changed keys are patched. Comments, blank lines, and ordering on untouched lines remain intact byte-for-byte.

## 8. Validation Rules & Safety Limits

- Maximum file size: **10 MiB**
- Parser limits: `oneyaml::Limits::untrusted()` (protects against alias fan-out / billion laughs and excessive nesting)
- Duplicate mapping keys: **Error**
- Unsupported `formatVersion`: **Error**
- Unknown top-level fields: **Warning** (forward-compatible)
- Plaintext secret variable values: **Warning**
