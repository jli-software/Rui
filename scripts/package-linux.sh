#!/usr/bin/env bash
# Schnürt aus target/release/rui das Linux-Paket, das im Release hängt und
# das install.sh herunterlädt:
#
#   dist/rui-linux-<arch>.tar.gz
#     rui-linux-<arch>/
#       rui            die Binary
#       install.sh     derselbe Installer wie im Repository
#       icons/<n>.png  32 … 512 px
#       LICENSE  README.md
#
# Vorher: cargo build --release -p rui
set -euo pipefail
cd "$(dirname "$0")/.."

arch="$(uname -m)"
[[ "$arch" == "arm64" ]] && arch="aarch64"
name="rui-linux-$arch"
binary="target/release/rui"
[[ -x "$binary" ]] || { echo "$binary fehlt – erst: cargo build --release -p rui" >&2; exit 1; }

stage="dist/$name"
rm -rf "$stage" "dist/$name.tar.gz"
mkdir -p "$stage/icons"
install -m 755 "$binary" "$stage/rui"
install -m 755 install.sh "$stage/install.sh"
install -m 644 LICENSE README.md "$stage/"
for size in 32x32 64x64 128x128 256x256 512x512; do
    install -m 644 "packaging/icons/$size.png" "$stage/icons/$size.png"
done
tar -czf "dist/$name.tar.gz" -C dist "$name"
rm -rf "$stage"
echo "==> dist/$name.tar.gz"
