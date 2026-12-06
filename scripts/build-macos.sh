#!/usr/bin/env bash
# Build WarrantyFetch.app for macOS (Apple Silicon; builds for the Mac it runs on). Requires Rust (https://rustup.rs) and Xcode CLT.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
# Keep your home folder (and user name) out of the binary's embedded source paths.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~"
cargo build --release
APP=dist/WarrantyFetch.app
rm -rf "$APP"; mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/warrantyfetch "$APP/Contents/MacOS/WarrantyFetch"
# Icon
ICONSET=$(mktemp -d)/WarrantyFetch.iconset; mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
  sips -z $s $s assets/icon.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  d=$((s*2)); sips -z $d $d assets/icon.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/WarrantyFetch.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>WarrantyFetch</string>
  <key>CFBundleDisplayName</key><string>WarrantyFetch</string>
  <key>CFBundleIdentifier</key><string>com.warrantyfetch.app</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleExecutable</key><string>WarrantyFetch</string>
  <key>CFBundleIconFile</key><string>WarrantyFetch</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>NSHumanReadableCopyright</key><string>Copyright (c) 2026 Don Horrox. MIT License.</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
# ---------------------------------------------------------------- signing
# macOS Keychain remembers "Always Allow" per code-signing identity. Ad-hoc
# signatures change on every build, so each rebuild would prompt again. We sign
# with a stable identity instead:
#   1. $WARRANTYFETCH_SIGN_IDENTITY if set (e.g. your "Developer ID Application: ..." cert), else
#   2. a local self-signed "WarrantyFetch Local Code Signing" certificate, created once
#      in your login keychain (no Apple account needed).
IDENTITY="${WARRANTYFETCH_SIGN_IDENTITY:-WarrantyFetch Local Code Signing}"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

if ! security find-identity -p codesigning "$KEYCHAIN" | grep -q "\"$IDENTITY\""; then
  if [ -n "${WARRANTYFETCH_SIGN_IDENTITY:-}" ]; then
    echo "Signing identity '$IDENTITY' not found in your keychain." >&2; exit 1
  fi
  echo "Creating one-time local code-signing certificate '$IDENTITY'..."
  TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
  cat > "$TMP/cs.cnf" <<CNF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $IDENTITY
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
CNF
  /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
    -keyout "$TMP/key.pem" -out "$TMP/cert.pem" -config "$TMP/cs.cnf" 2>/dev/null
  P12PASS=$(/usr/bin/openssl rand -hex 16)
  /usr/bin/openssl pkcs12 -export -inkey "$TMP/key.pem" -in "$TMP/cert.pem" \
    -name "$IDENTITY" -out "$TMP/id.p12" -passout "pass:$P12PASS" 2>/dev/null
  security import "$TMP/id.p12" -k "$KEYCHAIN" -P "$P12PASS" -T /usr/bin/codesign >/dev/null
  # Trust it for code signing (macOS may ask for your login password once).
  security add-trusted-cert -r trustRoot -p codeSign -k "$KEYCHAIN" "$TMP/cert.pem" || true
  rm -f "$TMP/key.pem"
fi

if codesign --force --deep --options runtime --timestamp=none --sign "$IDENTITY" "$APP" 2>/tmp/warrantyfetch-codesign.err; then
  echo "Signed with stable identity: $IDENTITY"
else
  cat /tmp/warrantyfetch-codesign.err >&2
  echo "WARNING: stable signing failed; falling back to ad-hoc. Keychain will re-prompt after each rebuild." >&2
  codesign --force --deep --sign - "$APP"
fi
codesign --verify --strict "$APP" && echo "Built $APP (v$VERSION)"
