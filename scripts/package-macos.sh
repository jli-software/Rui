#!/usr/bin/env bash
# Baut aus target/release/rui die Mac-App und packt sie:
#
#   dist/Rui.app                     die App (ad-hoc signiert, nicht notarisiert)
#   dist/rui-macos-<arch>.zip        für install.sh und zum Entpacken
#   dist/rui-macos-<arch>.dmg        zum Ziehen in den Programme-Ordner
#
#   ./scripts/package-macos.sh [--no-dmg]
#
# Vorher: cargo build --release -p rui
set -euo pipefail
cd "$(dirname "$0")/.."

version="$(./scripts/version.sh)"
short="${version%%-*}"
arch="$(uname -m)"
[[ "$arch" == "x86_64" ]] || arch="arm64"
binary="target/release/rui"
[[ -x "$binary" ]] || { echo "$binary fehlt – erst: cargo build --release -p rui" >&2; exit 1; }

app="dist/Rui.app"
rm -rf "$app" "dist/rui-macos-$arch.zip" "dist/rui-macos-$arch.dmg"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "$binary" "$app/Contents/MacOS/rui"
install -m 644 packaging/icons/rui.icns "$app/Contents/Resources/rui.icns"
sed -e "s/@VERSION@/$version/g" -e "s/@SHORT_VERSION@/$short/g" \
    packaging/macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist" >/dev/null

# Ad-hoc-Signatur über die ganze App: Apple Silicon startet nichts
# Unsigniertes, und die Signatur muss Info.plist und Icon mit einschliessen.
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict "$app"

# --keepParent: Im Zip liegt Rui.app selbst, nicht sein Inhalt.
ditto -c -k --sequesterRsrc --keepParent "$app" "dist/rui-macos-$arch.zip"
echo "==> dist/rui-macos-$arch.zip"

if [[ "${1:-}" != "--no-dmg" ]]; then
    stage="$(mktemp -d)"
    trap 'rm -rf "$stage"' EXIT
    cp -R "$app" "$stage/"
    ln -s /Applications "$stage/Applications"
    hdiutil create -quiet -volname "Rui $version" -srcfolder "$stage" -ov \
        -format UDZO "dist/rui-macos-$arch.dmg"
    echo "==> dist/rui-macos-$arch.dmg"
fi
