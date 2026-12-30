# Privacy Commitment

SOLARIS is **100% offline-first and privacy-respecting**:

- **Zero accounts or cloud sync:** All collections, environments, cookies, settings, and history remain strictly on your device.
- **Zero telemetry or analytics:** No usage events, crash reports, or tracking beacons are collected or transmitted.
- **Zero external CDNs:** No Google Fonts or remote scripts are loaded by the UI.
- **Local developer utilities:** JSON formatting, JWT decoding/verification, hashing, Base64, UUID generation, timestamp conversion, and regex testing all run locally in Rust.
- **Transparent network activity:** The only outbound connections SOLARIS makes are the API requests, OAuth flows, or WebSocket connections you explicitly trigger.
- **History privacy:** By default, sensitive headers are redacted before writing to local SQLite history, and saving response bodies can be toggled off in Settings.
