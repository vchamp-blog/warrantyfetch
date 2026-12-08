# Installation Guide

[← Back to README](../README.md)

WarrantyFetch is a single, self-contained application with no runtime, no installer framework and no background services. Download the latest release for your platform from **[GitHub Releases](https://github.com/vchamp-blog/warrantyfetch/releases)**, then follow the steps for your platform:

- [macOS](#macos)
- [Windows](#windows)
- [Linux](#linux)
- [Building from source](#building-from-source)
- [Updating](#updating)
- [Uninstalling](#uninstalling)

---

## macOS

**Requirements:** macOS 11 Big Sur or later on Apple Silicon (M-series). The release download does not run on Intel Macs. Intel users can try [building from source](#building-from-source), but this is not tested or supported.

### Option A: Install a pre-built `WarrantyFetch.app`

1. Download the macOS archive from [Releases](https://github.com/vchamp-blog/warrantyfetch/releases) and unzip it. You will see `WarrantyFetch.app`.
2. Drag **WarrantyFetch.app** into your **Applications** folder.
3. Open it from Launchpad, Spotlight or Finder.

> [!IMPORTANT]
> **First launch on a downloaded build.** Gatekeeper may block an app that isn't notarized by Apple. If you see *"WarrantyFetch can't be opened because Apple cannot check it for malicious software"*:
> 1. Open **System Settings → Privacy & Security**.
> 2. Scroll down to the message about WarrantyFetch and click **Open Anyway**.
> 3. Confirm with your password or Touch ID.
>
> You only need to do this once.

### Option B: Build the app yourself

Building locally produces a signed `WarrantyFetch.app` on your own Mac, so Gatekeeper won't block it.

1. Open **Terminal**.
2. Get the source code, either by downloading the source archive from [Releases](https://github.com/vchamp-blog/warrantyfetch/releases) or by cloning the repository, then run:

```bash
git clone https://github.com/vchamp-blog/warrantyfetch.git && cd warrantyfetch   # or cd into the extracted archive
xcode-select -p >/dev/null 2>&1 || xcode-select --install
command -v cargo >/dev/null || { curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y; }
source "$HOME/.cargo/env"
bash scripts/build-macos.sh && open dist/WarrantyFetch.app
```

- The first two lines install the **Xcode Command Line Tools** and **Rust** only if they aren't already present. If the Xcode installer window appears, let it finish and then run the commands again.
- The first build takes about 2 to 4 minutes. Later builds are faster.
- The finished app is written to `dist/WarrantyFetch.app`. Drag it into **Applications**.

**About code signing.** The build script signs the app with a local, self-signed certificate called **WarrantyFetch Local Code Signing**. It creates this certificate in your login keychain the first time you run it, and macOS may ask for your login password once to trust it. Because the signature stays the same from build to build, macOS remembers your Keychain permission across rebuilds and updates.

To sign with your own Apple Developer certificate instead, set this before building:

```bash
export WARRANTYFETCH_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)"
```

### Keychain access prompt

The first time WarrantyFetch reads or saves your API credentials, macOS asks:

> *"WarrantyFetch wants to access key "com.warrantyfetch.app" in your keychain."*

Enter your login password and click **Always Allow**. You won't be asked again unless the app's signature changes.

---

## Windows

**Requirements:** Windows 10 version 1809 or later, Windows 11, or Windows Server 2019 or later (x64).

1. Extract `WarrantyFetch-1.0.1-windows-x64.zip` to a folder of your choice, for example `C:\Program Files\WarrantyFetch` or `%LOCALAPPDATA%\Programs\WarrantyFetch`.
2. Double-click **WarrantyFetch.exe**.
3. Optional: right-click `WarrantyFetch.exe` and choose **Pin to Start** or **Send to → Desktop (create shortcut)**.

> [!IMPORTANT]
> **Microsoft Defender SmartScreen.** The executable isn't code-signed, so on first launch Windows may show *"Windows protected your PC"*. Click **More info**, then **Run anyway**. You only need to do this once per copy of the file.

> [!TIP]
> **Enterprise deployment.** WarrantyFetch is a single portable `.exe` with no installer and no registry changes, so you can deploy it with Intune, SCCM/MECM, Group Policy file copy, or any software distribution tool. To get rid of the SmartScreen prompt in managed environments, sign the executable with your organization's code-signing certificate:
>
> ```powershell
> # PowerShell 7
> $cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert | Select-Object -First 1
> Set-AuthenticodeSignature -FilePath .\WarrantyFetch.exe -Certificate $cert -TimestampServer 'http://timestamp.digicert.com'
> ```

Credentials are stored in **Windows Credential Manager** under **Windows Credentials → Generic Credentials**.

---

## Linux

**Requirements:**

- x86_64 with glibc 2.28 or newer: RHEL / Rocky / AlmaLinux 8+, Ubuntu 20.04+, Debian 11+, Fedora, openSUSE Leap 15.4+ and others.
- A graphical session (X11 or Wayland) with OpenGL 2.0+ or OpenGL ES 2.0+.
- To keep credentials between sessions: a running **Secret Service** provider such as **GNOME Keyring** (default on GNOME) or **KWallet** (KDE).

### Install

```bash
tar xzf warrantyfetch-1.0.1-linux-x64.tar.gz
cd warrantyfetch-1.0.1-linux-x64
./install.sh
```

`install.sh` installs everything for your user only and doesn't need root:

| File | Location |
|---|---|
| Application | `~/.local/bin/warrantyfetch` |
| Icon | `~/.local/share/icons/hicolor/256x256/apps/warrantyfetch.png` |
| Menu shortcut | `~/.local/share/applications/warrantyfetch.desktop` |

Launch **WarrantyFetch** from your application menu, or run `~/.local/bin/warrantyfetch`.

**Running without installing:** you can also run the binary straight from the extracted folder with `./warrantyfetch`.

### Dependencies (minimal or server installs)

Most desktop distributions already have everything WarrantyFetch needs. On minimal installs, add the libraries for your distribution:

```bash
# Debian / Ubuntu
sudo apt install libxkbcommon-x11-0 libgl1 libegl1 gnome-keyring

# RHEL / Rocky / Alma / Fedora
sudo dnf install libxkbcommon-x11 mesa-libGL mesa-libEGL gnome-keyring
```

> [!NOTE]
> If no Secret Service is available, WarrantyFetch still works, but your credentials are only kept until you close the app. A message in **Settings** tells you when this is the case.

---

## Building from source

Every platform needs **Rust 1.85 or newer**, installed from <https://rustup.rs>.

| Platform | Extra prerequisites | Command |
|---|---|---|
| macOS | Xcode Command Line Tools | `bash scripts/build-macos.sh` |
| Windows | Visual Studio Build Tools (C++ workload) | `cargo build --release` |
| Linux | `build-essential` / `gcc`, `pkg-config` | `cargo build --release` |

The compiled binary is written to `target/release/` (`warrantyfetch` or `warrantyfetch.exe`).

**Cross-compiling for Windows from Linux:**

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64
cargo build --release --target x86_64-pc-windows-gnu
```

**A Linux build for older distributions (glibc 2.28)** uses [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild):

```bash
pip install ziglang && cargo install cargo-zigbuild
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28
```

**Run the tests:**

```bash
cargo test                    # unit tests
cargo test -- --ignored       # live TLS check against Dell's API (expects an auth rejection)
```

---

## Updating

Replace the application with the new version: drag the new `WarrantyFetch.app` into Applications, extract the new `WarrantyFetch.exe` over the old one, or re-run `install.sh`. Your saved credentials and preferences are kept.

---

## Uninstalling

Delete the application, then optionally remove the stored data:

| Platform | Remove credentials | Remove preferences and logs |
|---|---|---|
| **macOS** | In WarrantyFetch: **Settings → Remove Stored**, or in **Keychain Access**, delete the item `com.warrantyfetch.app` | `~/Library/Application Support/com.WarrantyFetch.WarrantyFetch/` |
| **Windows** | In WarrantyFetch: **Settings → Remove Stored**, or in **Credential Manager → Windows Credentials**, remove the entry containing `com.warrantyfetch.app` | `%APPDATA%\WarrantyFetch\` and `%LOCALAPPDATA%\WarrantyFetch\` |
| **Linux** | In WarrantyFetch: **Settings → Remove Stored**, or in **Seahorse** (Passwords and Keys) / **KWalletManager**, delete `com.warrantyfetch.app` | `~/.config/warrantyfetch/` and `~/.local/share/warrantyfetch/` |

**Linux:** also remove the files that `install.sh` created:

```bash
rm ~/.local/bin/warrantyfetch ~/.local/share/applications/warrantyfetch.desktop \
   ~/.local/share/icons/hicolor/256x256/apps/warrantyfetch.png
```

**macOS, optional:** remove the local signing certificate. Open **Keychain Access → login → My Certificates** and delete **WarrantyFetch Local Code Signing**.
