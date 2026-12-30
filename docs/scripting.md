# Scripting & Assertions

SOLARIS supports two testing mechanisms:

## 1. Declarative YAML Assertions (`tests:`)

```yaml
tests:
  - name: Status is 200
    type: status
    expected: 200
    enabled: true
  - name: Has user name
    type: json-path
    target: $.users[0].name
    expected: Ada
    enabled: true
  - name: Fast response
    type: response-time-lt
    expected: 500
    enabled: true
```

Supported assertion types: `status`, `header`, `json-path`, `body-contains`, `body-equals`, `response-time-lt`.

## 2. Sandboxed JavaScript (`scripts:`)

Powered by **QuickJS-NG** (`rquickjs`) with:
- **32 MiB** memory limit
- **1 MiB** stack limit
- **2,000 ms** execution timeout (interrupt handler)
- **No** filesystem, network, or subprocess access

### Compatibility Layer (`pm.*`)

Supported APIs:
- `pm.test(name, fn)`
- `pm.expect(value)` — `.to`, `.be`, `.have`, `.not`, `.equal`, `.eql`, `.include`, `.property`, `.above`, `.below`, `.lengthOf`, `.match`, `.a`, `.an`, `.ok`, `.true`, `.false`, `.null`, `.undefined`, `.exist`
- `pm.response` — `code`, `status`, `responseTime`, `responseSize`, `text()`, `json()`, `headers.get(name)`, `to.have.status()`, `to.have.header()`, `to.have.body()`
- `pm.request` — `method`, `url`
- `pm.environment` — `get`, `set`, `unset`, `has`
- `pm.variables` / `pm.collectionVariables` — `get`, `set`, `unset`
- `console.log`, `console.info`, `console.warn`, `console.error`

> **Compatibility note:** SOLARIS provides a focused, tested subset of the Postman scripting API. Node.js built-ins (`require`, `fs`, `crypto`), `pm.sendRequest`, and full Chai plugins are intentionally unsupported inside the offline sandbox.
