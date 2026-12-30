# Importing & Exporting

## Supported Imports

| Format | Notes |
|--------|-------|
| **cURL** | Methods, headers, query params, `-d`/`--data-raw`/`--data-urlencode`/`-F`/`-u`, flags warning if `-k` used |
| **Postman Collection v2.1** | Folders, requests, headers, query params, JSON/raw/form/GraphQL bodies, basic/bearer/apikey auth; warns on unsupported auth and omits secret values from YAML |
| **Postman Environment** | Variables and secret markers (values omitted for security) |
| **OpenAPI 3.x / Swagger 2.0** | JSON or YAML specs, grouped into folders by first tag |
| **Bruno (`.bru`)** | Directory walk converting requests, headers, and JSON bodies |
| **Native YAML v1** | Open any SOLARIS collection directory directly |

## Supported Exports

- Native YAML collections (direct directory copy / Git)
- cURL command (single request)
- Postman Collection v2.1 JSON
- OpenAPI 3.0.3 YAML
