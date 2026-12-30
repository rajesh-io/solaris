# Environment Variables & Precedence

SOLARIS supports `{{variable_name}}` interpolation in URLs, headers, query parameters, bodies, auth fields, and scripts.

## Precedence Order (Lowest → Highest)

1. **Global variables**
2. **Collection variables** (`collection.yaml`)
3. **Folder variables** (`folder.yaml`)
4. **Environment variables** (`environments/<env>.yaml`)
5. **Request variables** (`request.yaml`)
6. **Local variables**
7. **Script runtime overrides** (`pm.environment.set` / `pm.variables.set`)

## Built-in Dynamic Variables

- `{{$uuid}}` / `{{$guid}}` — Random UUID v4
- `{{$uuidv7}}` — Time-ordered UUID v7
- `{{$timestamp}}` — Current Unix timestamp (seconds)
- `{{$timestampMs}}` — Current Unix timestamp (milliseconds)
- `{{$isoTimestamp}}` — Current ISO-8601 UTC timestamp
- `{{$randomInt}}` — Random integer (0–999)

## Secret Variables

Mark sensitive entries `secret: true` in YAML without a `value` field. SOLARIS stores the actual value in Windows Credential Manager via `keyring` and masks it in all previews, logs, and history records.
