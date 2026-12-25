Hezhou Editor — Windows Packages
===============================

Build prerequisites:
- Rust toolchain
- Mono 6.12 (mcs/runtime)
- Windows 10 SDK (`makeappx.exe`, `signtool.exe`), normally on windows-latest

Build unsigned:

```powershell
powershell -ExecutionPolicy Bypass -File installer/windows/build_msix.ps1
```

Build and sign with a certificate:

```powershell
powershell -ExecutionPolicy Bypass -File installer/windows/build_msix.ps1 `
  -CertificatePath C:\path\hezhou.pfx -CertificatePassword password
```

Output: `dist/HezhouEditor-<version>.msix`

MSI (WiX v5):

```powershell
dotnet tool install --global wix --version 5.0.2
$env:PATH = "$env:USERPROFILE\.dotnet\tools;$env:PATH"
powershell -ExecutionPolicy Bypass -File installer/windows/build_msi.ps1
```

Output: `dist/HezhouEditor-<version>.msi`

Both installers launch `hezhou_launcher.exe`, which starts the editor without
opening a console window.

For a standard Windows installation, open the MSI. It needs no separate certificate.

For the self-signed MSIX, verify the matching certificate from the same release
and its fingerprint before trusting it in Local Machine → Trusted People.
Then run `Add-AppxPackage .\HezhouEditor-1.1.0.msix`.

Both packages include the Player, templates, package registry and plugins.
When using `-SkipBuild`, prepare the editor and its managed DLL, then build the
Player from `engine/` with
`cargo build --release -p hezhou-player --bin hezhou-player --features standalone,mono-host`.

The editor copies runtime files to `%LOCALAPPDATA%\Hezhou\Editor` at first
launch. Updates replace only unedited files recorded in the local manifest.
Local edits, custom scripts and prefabs stay in place.
