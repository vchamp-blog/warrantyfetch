# Security

[← Back to README](../README.md)

WarrantyFetch handles API credentials that grant access to your organization's Dell asset data. This page describes how that information is protected.

## Summary

| Area | Protection |
|---|---|
| **Credentials at rest** | Stored only in the OS secure credential store: macOS Keychain, Windows Credential Manager (DPAPI-encrypted), or Linux Secret Service. Never written to disk in plain text |
| **Credentials in memory** | Held in zero-on-drop secret containers. Form buffers are wiped when the Settings dialog closes |
| **Credentials in the UI** | The stored Shared Secret is never shown again. The field accepts paste but not copy |
| **Data in transit** | HTTPS only, TLS 1.2 or TLS 1.3 (rustls), with full certificate validation against the OS trust store |
| **Access tokens** | Kept in memory only, refreshed automatically before they expire, and never persisted or logged |
| **Logs** | Secrets, tokens, `Authorization` and cookie headers are always redacted. The Client ID is partly masked |
| **Results** | Kept in memory for the session only. Nothing is written to disk unless you export |
| **Network footprint** | One host: `apigtwb2c.us.dell.com`. No telemetry, analytics or auto-update calls |

## Credentials

- **One keychain item.** The Client ID and Shared Secret are stored together as a single credential (service `com.warrantyfetch.app`, account `dell-api-credentials`). The credential store encrypts it using your OS login.
- **Read once, written only on change.** Credentials are read at startup and written only when you save values that are different from what's stored.
- **Removal.** **Settings → Remove Stored** deletes the credential from the OS store.
- **No fallback to files.** If no secure store is available (for example, a Linux session without a Secret Service), credentials are kept in memory for the current session only and are never written to a file.

## Transport security

- The HTTP client refuses plain `http://` connections.
- The minimum TLS version is **1.2**. TLS 1.3 is preferred when the server supports it.
- Certificates are checked against the **operating system's trust store**, so corporate root CAs deployed by IT are honored and nothing is pinned or bypassed.
- **Redirects are disabled**, so credentials or tokens can't be forwarded to another host.
- Connect and request timeouts (15 s and 60 s) stop requests from hanging indefinitely.
- Responses larger than 16 MB are rejected.

## Input and output handling

- Service tags are checked against a strict pattern (5 to 7 ASCII letters and digits) before they're sent, and are URL-encoded in the request.
- Imported files are limited to 10 MB.
- **CSV export protects against formula injection** (CWE-1236): any value starting with `=`, `+`, `-` or `@` is prefixed with an apostrophe so spreadsheet apps treat it as text.

## Logging

| Level | Contents |
|---|---|
| Normal (default) | Startup, lookups, counts, errors and file operations |
| Debug (opt-in) | Request URLs and service tags, headers, timings and full response bodies |

At **every** level:

- JSON fields whose names end in `token`, or that contain `secret`, `password`, `authorization`, `cookie` or `apikey`, are replaced with `[REDACTED]`.
- `Authorization`, `Proxy-Authorization`, `Cookie` and `Set-Cookie` headers are replaced with `[REDACTED]`.
- A non-JSON body that mentions a credential keyword is not logged at all; only its size is recorded.
- Log files rotate at 5 MB.

Service tags and warranty details **do** appear in debug logs. Treat debug logs as internal data and turn debug logging off when you're done troubleshooting.

## Code signing

| Platform | Default | Recommendation for enterprise rollout |
|---|---|---|
| macOS | Local self-signed identity, created by `build-macos.sh` | Sign with an Apple **Developer ID** and notarize |
| Windows | Unsigned | Sign with your organization's Authenticode certificate ([example](INSTALLATION.md#windows)) |
| Linux | Unsigned | Distribute through your internal package repository with checksums |

Each release is published with a `SHA256SUMS.txt` file. Verify a download before running it:

```bash
shasum -a 256 -c SHA256SUMS.txt          # macOS
sha256sum -c SHA256SUMS.txt              # Linux
```

```powershell
# PowerShell 7 (Windows)
Get-FileHash .\WarrantyFetch-1.0.1-windows-x64.zip -Algorithm SHA256
```

## Reporting a vulnerability

Please report security issues **privately** to the maintainer through the contact options at [vchamp.net](https://vchamp.net/?utm_source=Github&utm_medium=Referral&utm_campaign=warrantyfetch&utm_content=Repository), rather than opening a public GitHub issue. Include steps to reproduce and the affected version.
