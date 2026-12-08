# Troubleshooting

[← Back to README](../README.md)

**Start here:** turn on **Settings → Diagnostics → Enable debug logging**, reproduce the problem, then open the log with **Help → 📄 Open log folder**. See the [User Guide](USER_GUIDE.md#12-diagnostics-and-debug-logging) for details. Debug logs are safe to share because secrets and tokens are always redacted.

## Contents

- [Error messages](#error-messages)
- [Credential and keychain issues](#credential-and-keychain-issues)
- [Network and proxy issues](#network-and-proxy-issues)
- [Lookup results](#lookup-results)
- [Display and startup issues](#display-and-startup-issues)
- [Reading the log](#reading-the-log)
- [FAQ](#faq)

---

## Error messages

| Message | Cause | Fix |
|---|---|---|
| **Add your Dell API credentials in Settings first.** | No Client ID or Shared Secret is saved | Open **Settings** and enter both values ([User Guide §3](USER_GUIDE.md#3-configuring-credentials)) |
| **Authentication failed (401 Unauthorized). Check your Client ID and Client Secret.** | Dell rejected the credentials | Copy both values again from TechDirect, paste them with the **📋 Paste** buttons, and click **Test Connection**. Make sure the key is for the **Production** environment and is still active |
| **Authentication failed (400 Bad Request)…** | Usually a malformed or incomplete Client ID/Secret | As above. Watch for missing characters at the start or end |
| **Dell API returned HTTP 403: …** | Your key isn't entitled to the Warranty API | Confirm in TechDirect that **Warranty API** access is approved for this key |
| **Dell API returned HTTP 429: …** | Rate limit reached | WarrantyFetch already retries automatically. Wait a minute and try again, or look up fewer tags at a time |
| **Dell API returned HTTP 5xx: …** | A problem on Dell's side | WarrantyFetch retries up to 3 times. Try again later |
| **Network error: … dns error …** | `apigtwb2c.us.dell.com` couldn't be resolved | Check your internet or VPN connection and DNS |
| **Network error: … tunnel error / proxy …** | A proxy blocked or failed the connection | See [Network and proxy issues](#network-and-proxy-issues) |
| **Network error: … invalid peer certificate / UnknownIssuer** | A TLS-inspecting proxy's certificate isn't trusted by this computer | Ask IT to deploy the proxy's root certificate to the OS trust store, or to exempt `apigtwb2c.us.dell.com` from inspection |
| **Network error: … operation timed out** | Slow or blocked connection | Check firewall rules for outbound HTTPS (TCP 443) to `apigtwb2c.us.dell.com` |
| **Unexpected response from Dell: …** | Dell returned something WarrantyFetch couldn't read | Enable debug logging, retry, and check the response body in the log |
| **No valid service tags found.** | Nothing in the input looked like a tag | Tags must be 5 to 7 letters and digits ([User Guide §4](USER_GUIDE.md#4-looking-up-service-tags)) |
| **…is larger than 10 MB and was not imported.** | The import file is too large | Split the file, or export only the tag column |
| **Clipboard is empty or unavailable.** | The 📋 Paste button found no text | Copy the value again. On Linux, make sure a clipboard manager or desktop session is running |
| **Export failed: …** | The target folder isn't writable, or the file is open in another app | Close the file in Excel or other apps, or choose a different folder |

---

## Credential and keychain issues

### macOS asks for Keychain access repeatedly

macOS remembers **Always Allow** per code signature. Prompts come back if:

- **The app was rebuilt with an ad-hoc signature.** Use `scripts/build-macos.sh`, which signs with the stable **WarrantyFetch Local Code Signing** certificate. If the build output shows *"stable signing failed; falling back to ad-hoc"*, check that your login keychain is unlocked and run the script again.
- **You clicked "Allow" instead of "Always Allow".** Click **Always Allow** at the next prompt.

To reset completely: open **Keychain Access**, delete the item named `com.warrantyfetch.app`, then re-enter your credentials in WarrantyFetch.

### Linux: "OS keychain unavailable: credentials are kept for this session only"

No Secret Service provider is running. Install and start one:

```bash
# GNOME / most desktops
sudo apt install gnome-keyring    # or: sudo dnf install gnome-keyring
# KDE: KWallet must be enabled under System Settings → KDE Wallet
```

Then log out and back in. On window-manager-only setups (i3, sway and similar), make sure `gnome-keyring-daemon` is started with your session and that `DBUS_SESSION_BUS_ADDRESS` is set.

### Windows: credentials aren't kept

Check **Control Panel → Credential Manager → Windows Credentials** for an entry containing `com.warrantyfetch.app`. Group Policy can disable Credential Manager for some account types. Ask IT whether *"Network access: Do not allow storage of passwords and credentials for network authentication"* is enabled.

---

## Network and proxy issues

WarrantyFetch needs outbound **HTTPS (TCP 443)** to one host:

```
apigtwb2c.us.dell.com
```

- **Proxies:** WarrantyFetch uses your system proxy settings, plus the `HTTPS_PROXY` / `HTTP_PROXY` / `NO_PROXY` environment variables. Example for Linux or macOS Terminal:
  ```bash
  HTTPS_PROXY=http://proxy.corp.local:8080 warrantyfetch
  ```
  PowerShell 7 on Windows:
  ```powershell
  $env:HTTPS_PROXY = 'http://proxy.corp.local:8080'; & .\WarrantyFetch.exe
  ```
- **TLS inspection:** WarrantyFetch validates certificates against the **operating system's trust store**. If your organization's inspection certificate is already trusted by the OS (as it is for browsers), WarrantyFetch trusts it too.
- **TLS version:** WarrantyFetch only connects using TLS 1.2 or 1.3. A middlebox that forces older protocols will cause the connection to fail.
- **Redirects** are deliberately not followed. A captive portal or a proxy sign-in page will show up as an HTTP 3xx error.

**Quick connectivity test (PowerShell 7):**

```powershell
Test-NetConnection apigtwb2c.us.dell.com -Port 443
```

**macOS / Linux:**

```bash
curl -sS -o /dev/null -w "%{http_code}\n" https://apigtwb2c.us.dell.com/auth/oauth/v2/token -X POST
# Any HTTP status (e.g. 400 or 401) means the network path works.
```

---

## Lookup results

| Symptom | Explanation |
|---|---|
| A tag shows *Invalid service tag* | Dell doesn't recognize it. Check for typos, especially `0`/`O`, `1`/`I` and `5`/`S` |
| A tag shows *No record returned by Dell* | The tag was sent but omitted from Dell's response. This is common for non-Dell serial numbers, very old systems, or some OEM/rebranded systems |
| A tag shows *No entitlements found* | Dell knows the device but has no warranty records for it |
| Status shows **Unknown** | Dell returned no usable dates. Check the raw data with **{ }** |
| Summary dates differ from Dell's support website | The summary row shows the term of the **primary** (highest-ranked) service level, not the overall coverage window. Expand the row to see every service level and its dates. See [Service Levels](SERVICE_LEVELS.md) |
| Dates differ by one day from the raw JSON | Dell's timestamps are midnight **US Central** time written in UTC (for example `2029-12-03T05:59:59Z` is 2029/12/02 23:59:59 CST). WarrantyFetch shows the Central date, which matches Dell's support site. See [How dates are calculated](SERVICE_LEVELS.md#how-dates-are-calculated) |
| The summary row shows a lower service level than expected | The highest-ranked level has expired, so the highest **active** level is shown. Expand the row to see the expired term |
| A code shows *Unknown (XX)* | The code isn't in WarrantyFetch's reference table and Dell sent no description. Please [report it](https://github.com/vchamp-blog/warrantyfetch/issues) |
| Some input values were skipped | Only 5 to 7 character alphanumeric values are treated as tags. The status bar and the log list what was skipped |

---

## Display and startup issues

| Symptom | Fix |
|---|---|
| **Linux:** the app exits immediately with `libxkbcommon-x11.so could not be loaded` | `sudo apt install libxkbcommon-x11-0` (Debian/Ubuntu) or `sudo dnf install libxkbcommon-x11` (RHEL/Fedora) |
| **Linux:** the window is blank, or errors mention OpenGL/EGL/GLX | Install Mesa (`libgl1 libegl1` or `mesa-libGL mesa-libEGL`). In VMs, enable 3D acceleration or run with `LIBGL_ALWAYS_SOFTWARE=1 warrantyfetch` |
| **Linux:** `GLIBC_2.xx not found` | Your distribution is older than glibc 2.28 (RHEL 7, Ubuntu 18.04). Upgrade or build from source on that system |
| **Windows:** "Windows protected your PC" | Click **More info → Run anyway**, or sign the executable ([Installation Guide](INSTALLATION.md#windows)) |
| **Windows:** blank window over RDP or in a VM without a GPU | Update the display driver, or enable the VM's 3D/GPU acceleration. WarrantyFetch needs OpenGL 2.0 or newer |
| **macOS:** "WarrantyFetch can't be opened…" | **System Settings → Privacy & Security → Open Anyway**, or build locally ([Installation Guide](INSTALLATION.md#macos)) |
| Icons appear as empty boxes | Report it as a bug, including your OS version |
| Text is too small or too large | Use your OS display scaling. WarrantyFetch follows the system scale factor |

---

## Reading the log

Each line has a UTC timestamp, a level and a message:

```text
2026-12-05T14:02:11Z [INFO] WarrantyFetch 1.0.1 starting on macos aarch64
2026-12-05T14:02:11Z [INFO] Loaded API credentials from the OS keychain
2026-12-05T14:02:30Z [INFO] Starting lookup for 3 tag(s)
2026-12-05T14:02:30Z [INFO] Requesting OAuth token from Dell
2026-12-05T14:02:30Z [DEBUG] POST https://apigtwb2c.us.dell.com/auth/oauth/v2/token | headers: Accept: application/json, Content-Type: application/x-www-form-urlencoded | form: client_id=l7xx************cd, client_secret=[REDACTED], grant_type=client_credentials
2026-12-05T14:02:31Z [DEBUG] token response: HTTP 200 OK in 412 ms | headers: content-type: application/json, ...
2026-12-05T14:02:31Z [DEBUG] Token response body (115 bytes): {"access_token":"[REDACTED]","expires_in":3600,"scope":"oob","token_type":"Bearer"}
2026-12-05T14:02:31Z [INFO] OAuth token acquired (valid ~3600s)
2026-12-05T14:02:31Z [DEBUG] GET https://apigtwb2c.us.dell.com/PROD/sbil/eapi/v5/asset-entitlements?servicetags=7XK2Q93,4BJ8LM2,HZ1R0C3 | 3 tag(s), attempt 1 | headers: Accept: application/json, Authorization: Bearer [REDACTED]
2026-12-05T14:02:32Z [DEBUG] asset-entitlements response: HTTP 200 OK in 655 ms | headers: ...
2026-12-05T14:02:32Z [DEBUG] Response body (4211 bytes): [{"serviceTag":"7XK2Q93", ...}]
2026-12-05T14:02:32Z [INFO] Lookup complete: 3 tag(s) queried.
```

| Level | Meaning |
|---|---|
| `INFO` | Normal activity. Always logged |
| `WARN` | Something was skipped or retried, but the app carried on |
| `ERROR` | An action failed. The message matches what the status bar shows |
| `DEBUG` / `TRACE` | Detailed request and response data. Only logged when debug logging is on |

---

## FAQ

**Does WarrantyFetch send my data anywhere besides Dell?**
No. The only network connections go to `apigtwb2c.us.dell.com`. There's no telemetry, no analytics and no update check.

**Are my results saved?**
No. Results live in memory and are discarded when you close the app. Export them to keep a copy.

**How many tags can I look up at once?**
There's no limit in WarrantyFetch. Tags are sent in batches of 100, which is Dell's per-request maximum. Very large lists (thousands of tags) take longer and may run into Dell's rate limits, which WarrantyFetch handles with automatic retries.

**Why is a device "Active" but counted as "Expiring Soon"?**
It's still covered today, so its status is Active, but its coverage ends within 90 days. See [Summary widgets](USER_GUIDE.md#7-summary-widgets).

**Can several people share one set of API credentials?**
Technically yes, but every request counts against the same key's rate limit, and the secret has to be shared. Dell TechDirect lets you create separate keys per user or team, which is the better practice.

**Can I use WarrantyFetch without saving credentials?**
Yes. If you enter credentials and the system's credential store is unavailable, they're kept in memory until you close the app.

**How do I report a bug or request a feature?**
Open an issue at <https://github.com/vchamp-blog/warrantyfetch/issues>. Include your OS and version, the WarrantyFetch version (**Help → About**), and the relevant part of a debug log.
