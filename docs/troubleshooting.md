# Troubleshooting

### `File conflict detected` when saving
Another editor (such as VS Code) or `git pull` modified the YAML file after SOLARIS loaded it. Click **Reload** on the external-edit banner to pull the latest disk version safely without losing edits.

### `TLS certificate verification failed`
Verify your server uses a valid certificate chain, or configure a custom PEM/DER CA bundle in **Request → Settings → Custom CA Certificate Path**. Avoid disabling verification in production.

### `Unresolved variable(s)` warning
Make sure the correct environment is selected in the request bar dropdown and that any `secret: true` variables have values set in **Environments**.

### WebView2 missing on older Windows 10 systems
Use the NSIS installer (`-setup.exe`), which automatically installs the WebView2 Evergreen Bootstrapper if needed.
