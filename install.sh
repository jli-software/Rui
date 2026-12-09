#!/usr/bin/env bash
# Installs Rui for the current user on Linux or macOS – from the latest
# GitHub release or from an already extracted package.
#
#   curl -fsSL https://raw.githubusercontent.com/jli-software/Rui/main/install.sh | bash
#   curl -fsSL .../install.sh | bash -s -- --version v1.0.0
#   curl -fsSL .../install.sh | bash -s -- --uninstall
#
# Inside the Linux tarball it installs the binary next to it instead of
# downloading. No root needed; afterwards `rui file.txt` works in the terminal.
#
# Linux (XDG, like Rui 0.6.x):
#   ~/.local/share/rui/rui                          the binary
#   ~/.local/bin/rui                                symlink, for the terminal
#   ~/.local/share/applications/rui.desktop         launcher and "Open with"
#   ~/.local/share/icons/hicolor/<n>/apps/rui.png   icon
#
# macOS:
#   /Applications/Rui.app (or ~/Applications if /Applications is not writable)
#   ~/.local/bin/rui                                symlink into the app
#
# Settings, session and notes live elsewhere and are never touched.
set -euo pipefail

repo="jli-software/Rui"
bin_link="$HOME/.local/bin/rui"
version=""      # empty = latest release
source_dir=""   # set = install from this folder, no download
action="install"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --uninstall) action="uninstall"; shift ;;
        --version)   version="${2:-}"; shift 2 ;;
        --from)      source_dir="${2:-}"; shift 2 ;;
        -h|--help)
            echo "install.sh [--version vX.Y.Z] [--from DIRECTORY] [--uninstall]"
            exit 0 ;;
        *) echo "Unknown option: $1" >&2; exit 1 ;;
    esac
done

os="$(uname -s)"
case "$os" in
    Linux)  ;;
    Darwin) ;;
    *) echo "Rui's install.sh supports Linux and macOS. On Windows use rui-setup.exe." >&2; exit 1 ;;
esac

machine="$(uname -m)"
case "$os/$machine" in
    Linux/x86_64)          asset="rui-linux-x86_64.tar.gz" ;;
    Linux/aarch64|Linux/arm64) asset="rui-linux-aarch64.tar.gz" ;;
    Darwin/arm64)          asset="rui-macos-arm64.zip" ;;
    *)
        echo "No prebuilt Rui for $os/$machine." >&2
        echo "Build from source: https://github.com/$repo#build" >&2
        exit 1 ;;
esac

download() {
    command -v curl >/dev/null || { echo "curl is required." >&2; exit 1; }
    local url
    if [[ -n "$version" ]]; then
        url="https://github.com/$repo/releases/download/$version/$asset"
    else
        # Redirects to the newest release without an API call (no rate limit).
        url="https://github.com/$repo/releases/latest/download/$asset"
    fi
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    echo "==> Download $asset"
    curl -fSL --progress-bar "$url" -o "$tmp/$asset"
}

link_cli() {
    local target="$1"
    echo "==> Terminal command $bin_link"
    mkdir -p "$(dirname "$bin_link")"
    # A real file named `rui` is someone else's; only links are replaced.
    if [[ -e "$bin_link" && ! -L "$bin_link" ]]; then
        echo "    $bin_link exists and is not a link – left alone." >&2
        return
    fi
    ln -sfn "$target" "$bin_link"
}

path_hint() {
    case ":$PATH:" in
        *":$HOME/.local/bin:"*) ;;
        *)
            echo
            echo "    Note: ~/.local/bin is not in PATH yet. Add it, e.g. for zsh:"
            echo "    echo 'export PATH=\"\$HOME/.local/bin:\$PATH\"' >> ~/.zprofile"
            ;;
    esac
}

# ===================================================================== macOS

if [[ "$os" == "Darwin" ]]; then
    apps="${RUI_APPS_DIR:-/Applications}"
    [[ -w "$apps" ]] || apps="$HOME/Applications"

    if [[ "$action" == "uninstall" ]]; then
        echo "==> Uninstall Rui"
        [[ -L "$bin_link" ]] && rm -f "$bin_link"
        for dir in "${RUI_APPS_DIR:-/Applications}" "$HOME/Applications"; do
            [[ -d "$dir/Rui.app" ]] && rm -rf "$dir/Rui.app"
        done
        echo "==> Removed. Settings and notes remain untouched."
        exit 0
    fi

    if [[ -n "$source_dir" ]]; then
        app_src="$source_dir/Rui.app"
        [[ -d "$app_src" ]] || { echo "No Rui.app in $source_dir." >&2; exit 1; }
    else
        download
        ditto -x -k "$tmp/$asset" "$tmp/app"
        app_src="$tmp/app/Rui.app"
    fi

    echo "==> Install Rui.app to $apps"
    mkdir -p "$apps"
    # Replace, don't merge: an old binary must not survive inside the bundle.
    rm -rf "$apps/Rui.app.new"
    ditto "$app_src" "$apps/Rui.app.new"
    rm -rf "$apps/Rui.app"
    mv "$apps/Rui.app.new" "$apps/Rui.app"
    # Downloaded with curl there is no quarantine flag; from a browser there
    # would be, and Gatekeeper would block the unsigned app.
    xattr -dr com.apple.quarantine "$apps/Rui.app" 2>/dev/null || true
    # Let Launch Services know the app and its file types right away.
    lsregister="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
    [[ -x "$lsregister" ]] && "$lsregister" -f "$apps/Rui.app" || true

    link_cli "$apps/Rui.app/Contents/MacOS/rui"

    echo
    echo "==> Done."
    echo "    rui file.txt         in the terminal"
    echo "    Rui                  in Launchpad / Spotlight"
    echo "    Default app:         Finder → Get Info → Open with: Rui → Change All"
    path_hint
    echo
    echo "    Uninstall:  curl -fsSL https://raw.githubusercontent.com/$repo/main/install.sh | bash -s -- --uninstall"
    exit 0
fi

# ===================================================================== Linux

data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
app_dir="$data_home/rui"
desktop_dir="$data_home/applications"
desktop_file="$desktop_dir/rui.desktop"
icon_root="$data_home/icons/hicolor"
sizes=(32x32 64x64 128x128 256x256 512x512)

refresh() {
    command -v update-desktop-database >/dev/null && update-desktop-database "$desktop_dir" 2>/dev/null || true
    command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -qtf "$icon_root" 2>/dev/null || true
}

if [[ "$action" == "uninstall" ]]; then
    echo "==> Uninstall Rui"
    [[ -L "$bin_link" ]] && rm -f "$bin_link"
    rm -f "$desktop_file"
    rm -rf "$app_dir"
    for size in "${sizes[@]}"; do rm -f "$icon_root/$size/apps/rui.png"; done
    refresh
    echo "==> Removed. Settings and notes remain untouched."
    exit 0
fi

# Running as a file next to a binary means: the extracted tarball.
if [[ -z "$source_dir" && -f "${BASH_SOURCE[0]:-}" ]]; then
    own_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    [[ -x "$own_dir/rui" ]] && source_dir="$own_dir"
fi
if [[ -z "$source_dir" ]]; then
    command -v tar >/dev/null || { echo "tar is required." >&2; exit 1; }
    download
    tar -xzf "$tmp/$asset" -C "$tmp"
    source_dir="$tmp/${asset%.tar.gz}"
fi
[[ -x "$source_dir/rui" ]] || { echo "No rui binary in $source_dir." >&2; exit 1; }

echo "==> Install binary to $app_dir"
mkdir -p "$app_dir"
# Next to it first, then rename: a running Rui keeps its old binary open.
install -m 755 "$source_dir/rui" "$app_dir/rui.new"
mv -f "$app_dir/rui.new" "$app_dir/rui"
[[ -f "$source_dir/install.sh" ]] && install -m 755 "$source_dir/install.sh" "$app_dir/install.sh"

link_cli "$app_dir/rui"

echo "==> Install icons to $icon_root"
for size in "${sizes[@]}"; do
    if [[ -f "$source_dir/icons/$size.png" ]]; then
        mkdir -p "$icon_root/$size/apps"
        install -m 644 "$source_dir/icons/$size.png" "$icon_root/$size/apps/rui.png"
    fi
done

echo "==> Install desktop entry to $desktop_file"
mkdir -p "$desktop_dir"
# Same text as rui_core::integration::desktop_entry() (Cmd/Ctrl+K in Rui).
# `%F`: several selected files arrive in one call, in one window.
cat > "$desktop_file" <<EOF
[Desktop Entry]
Type=Application
Name=Rui
GenericName=Text Editor
Comment=A fast, simple text editor
Exec="$app_dir/rui" %F
Icon=rui
Terminal=false
Categories=Utility;TextEditor;
Keywords=text;editor;notes;markdown;powershell;
MimeType=text/plain;text/markdown;text/x-markdown;text/csv;text/tab-separated-values;text/x-log;application/x-shellscript;text/x-shellscript;application/x-powershell;text/x-python;text/rust;text/x-csharp;text/x-go;text/x-sql;text/x-diff;text/x-patch;application/json;application/x-yaml;application/yaml;application/toml;application/xml;text/xml;text/x-ini;text/x-makefile;
StartupNotify=true
StartupWMClass=rui
EOF
refresh

echo
echo "==> Done."
echo "    rui file.txt         in the terminal"
echo "    Rui                  in the app launcher"
echo "    Default for .txt:    xdg-mime default rui.desktop text/plain"
path_hint
echo
echo "    Uninstall:  $app_dir/install.sh --uninstall"
