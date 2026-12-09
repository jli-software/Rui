#!/usr/bin/env bash
# Baut Rui aus diesem Repository und installiert es wie das Release – mit
# demselben install.sh. Für macOS und Linux; Windows nimmt das Setup aus
# GitHub Actions.
#
#   ./scripts/install-from-source.sh              bauen und installieren
#   ./scripts/install-from-source.sh --uninstall  wieder entfernen
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ "${1:-}" == "--uninstall" ]]; then
    exec bash ./install.sh --uninstall
fi

cargo build --release -p rui --locked
case "$(uname -s)" in
    Darwin)
        ./scripts/package-macos.sh --no-dmg
        exec bash ./install.sh --from dist
        ;;
    Linux)
        ./scripts/package-linux.sh
        stage="$(mktemp -d)"
        trap 'rm -rf "$stage"' EXIT
        tar -xzf dist/rui-linux-*.tar.gz -C "$stage"
        bash "$stage"/rui-linux-*/install.sh
        ;;
    *) echo "Only macOS and Linux; on Windows use rui-setup.exe." >&2; exit 1 ;;
esac
