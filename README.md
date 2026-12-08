<p align="center">
  <img src="docs/images/logo.png" alt="WarrantyFetch logo" width="112">
</p>

<h1 align="center">WarrantyFetch</h1>

<p align="center">
  <strong>Warranty and service-level lookup for Dell assets.</strong><br>
  A fast, secure, cross-platform desktop app that fetches Dell warranty coverage and support entitlements for one or many service tags.
</p>

<p align="center">
  <a href="https://github.com/vchamp-blog/warrantyfetch/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/vchamp-blog/warrantyfetch?label=version&color=0079B8"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-5EB715">
  <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust-B7410E">
</p>

<p align="center">
  <img src="docs/images/main-dark.png" alt="WarrantyFetch main window in dark mode" width="900">
</p>

---

## Overview

WarrantyFetch queries Dell's official **Asset Entitlements API (v5)**. For every service tag you give it, it shows a one-line summary, and you can expand that line to see **every service level** the device is entitled to.

**Summary row** (one per device):

| Field | Description |
|---|---|
| **Service Tag** | The Dell service tag (serial number), with a count of the device's service levels |
| **Model** | Product line, for example *PowerEdge R760* or *Latitude 7440* |
| **Status** | 🟢 **Active** or 🔴 **Expired** |
| **Start / End Date** | The term of the device's **primary** (highest-ranked) service level (`YYYY/MM/DD`) |
| **Days Left** | Days until that coverage ends (negative when expired) |
| **Service Level** | The highest level of support the device has, for example *ProSupport Plus Onsite with Technical Support* |

**Expanded rows** (click ⏵): one row for every entitlement term Dell returns, such as ProSupport Plus, 4 Hour 7x24 Onsite, Onsite Diagnosis or Keep Your Hard Drive. Each row has its own code, type (INITIAL or EXTENDED), status, dates and days left.

Three summary widgets at the top of the window give you an at-a-glance count of devices that are **Active**, **Expiring Soon** (within 90 days) and **Expired**.

## Features

- **Service-level breakdown.** Expand any device to see every entitlement term separately. The summary row automatically shows the highest-ranked level using a built-in [service level hierarchy](docs/SERVICE_LEVELS.md), with back-to-back terms (for example, a 3-year initial term plus a 2-year extension) combined into one continuous term.
- **Bulk lookup.** Paste or type any number of tags, separated by commas, semicolons, tabs, spaces, pipes or new lines.
- **File import.** Load tags from `.txt`, `.csv` or `.tsv` files with the **Import File** button, the **File** menu, or drag and drop. Header rows, hostnames and other non-tag values are ignored automatically.
- **Dashboard widgets.** Active, Expiring Soon and Expired counts. Click a widget to filter the results table.
- **Results that stay for the session.** Every lookup is kept until you close the app. Sort, filter, remove individual rows, refresh everything, or clear the table.
- **Raw API viewer.** See the exact JSON Dell returned for any device. You can copy it or save it as a `.json` file.
- **Export.** Save a **results CSV** (one row per device), a **service levels CSV** (one row per entitlement), or a formatted **text report** that includes service-level detail.
- **Dark and light themes.** A Clarity-inspired dark theme is the default, and a toggle switches to light mode. Your choice is remembered.
- **Secure by design.** API credentials are kept in your operating system's secure credential store, traffic is HTTPS-only with TLS 1.2 or newer, and logs never contain secrets.
- **Diagnostics.** Optional debug logging records full request and response detail, with all credentials redacted.

<p align="center">
  <img src="docs/images/main-light.png" alt="WarrantyFetch main window in light mode" width="900">
</p>

## Supported platforms

| Platform | Architecture | Minimum version | Credential store |
|---|---|---|---|
| **macOS** | Apple Silicon (arm64) | macOS 11 Big Sur | macOS Keychain |
| **Windows** | x64 | Windows 10 (1809) / Windows Server 2019 | Windows Credential Manager |
| **Linux** | x86_64 | glibc 2.28 (RHEL/Rocky/Alma 8+, Ubuntu 20.04+, Debian 11+, Fedora) | Secret Service (GNOME Keyring or KWallet) |

## Quick start

1. **Download** the latest build for your platform from [Releases](https://github.com/vchamp-blog/warrantyfetch/releases) and install it. See the [Installation Guide](docs/INSTALLATION.md).
2. **Get API credentials** (a Client ID and a Shared Secret) from the Dell API program through **Dell TechDirect**. See [Getting Dell API credentials](docs/USER_GUIDE.md#1-getting-dell-api-credentials).
3. Open **Settings → API credentials…**, paste your **Client ID** and **Shared Secret**, click **Test Connection**, then click **Save**.
4. Paste one or more service tags into the **Service Tags** box and click **🔍 Look Up**, or press <kbd>Ctrl</kbd>/<kbd>⌘</kbd> + <kbd>Enter</kbd>.

## Documentation

| Guide | What's inside |
|---|---|
| 📦 [Installation Guide](docs/INSTALLATION.md) | Installing, updating and uninstalling on macOS, Windows and Linux |
| 📘 [User Guide](docs/USER_GUIDE.md) | Every feature, step by step |
| 🛠️ [Troubleshooting](docs/TROUBLESHOOTING.md) | Error messages, log files, debug logging, FAQ |
| 🏷️ [Service Levels](docs/SERVICE_LEVELS.md) | Service level codes, the ranking hierarchy, and how dates are calculated |
| 🔒 [Security](docs/SECURITY.md) | How credentials and data are protected |
| 📝 [Changelog](CHANGELOG.md) | Release history |

## Building from source

WarrantyFetch is written in Rust (1.85 or newer).

```bash
git clone https://github.com/vchamp-blog/warrantyfetch.git
cd warrantyfetch
cargo build --release          # binary: target/release/warrantyfetch
./scripts/build-macos.sh       # macOS only: builds and signs dist/WarrantyFetch.app
```

See the [Installation Guide](docs/INSTALLATION.md#building-from-source) for platform-specific prerequisites.

## Author

**Don Horrox**
🌐 [vChamp](https://vchamp.net/?utm_source=Github&utm_medium=Referral&utm_campaign=warrantyfetch&utm_content=Repository) · 🐙 [github.com/vchamp-blog/warrantyfetch](https://github.com/vchamp-blog/warrantyfetch)

Developed with **Claude Opus 5.5** (Anthropic).

## Issues and feedback

Report bugs and request features on the [issue tracker](https://github.com/vchamp-blog/warrantyfetch/issues).

## License

WarrantyFetch is released under the [MIT License](LICENSE). Copyright (c) 2026 Don Horrox.

## Disclaimer

WarrantyFetch is an independent, community-developed tool and is not affiliated with, endorsed by, or sponsored by Dell Technologies. "Dell", "PowerEdge", "Latitude", "Precision", "ProSupport" and "TechDirect" are trademarks of Dell Inc. or its subsidiaries. Warranty data is provided by Dell's API. Always confirm critical coverage details with Dell.
