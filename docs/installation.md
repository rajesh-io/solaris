# Installation

## Windows 10 & Windows 11 (x64)

Download the latest artifacts from [GitHub Releases](https://github.com/rajesh-io/solaris/releases):

1. **NSIS Installer (Recommended):** `SOLARIS_<version>_x64-setup.exe`
   - Installs SOLARIS with a Start menu shortcut and clean uninstaller.
   - Downloads the Microsoft Edge WebView2 Runtime if not already present (preinstalled on Windows 11).
2. **MSI Installer:** `SOLARIS_<version>_x64_en-US.msi`
   - Suitable for managed/enterprise Windows deployment.
3. **Portable ZIP:** `SOLARIS_<version>_x64_portable.zip`
   - Extract anywhere and launch `solaris.exe`.

## Verifying Checksums (PowerShell)

```powershell
Get-FileHash .\SOLARIS_0.1.0_x64-setup.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

## Unsigned Binary Notice

Early `0.x` releases are not yet Authenticode-signed. Windows SmartScreen may show a warning ("Windows protected your PC"). Verify the SHA-256 checksum matches the GitHub Release, then click **More info → Run anyway** only if you trust the release source.
