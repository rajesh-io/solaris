# Collection Format Guide

SOLARIS collections are ordinary Git repositories containing human-readable YAML files.

```text
petstore-api/
├── collection.yaml          # Root metadata, defaults, variables, auth
├── .gitignore               # Protects local backup/secret files
├── environments/
│   ├── development.yaml
│   └── production.yaml
├── auth/
│   └── bearer-profile.yaml
└── folders/
    ├── users/
    │   ├── get-users.yaml
    │   └── create-user.yaml
    └── orders/
        └── get-orders.yaml
```

See [yaml-specification.md](yaml-specification.md) for the complete field reference and [`examples/petstore-api/`](../examples/petstore-api/) for a working example.
