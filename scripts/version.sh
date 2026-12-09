#!/usr/bin/env bash
# Gibt die Rui-Version aus dem Workspace-Cargo.toml aus (z. B. 1.0.0-alpha.8).
set -euo pipefail
cd "$(dirname "$0")/.."
sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1
