<div align="center">

<img src="assets/logo/rui.svg" width="96" height="96" alt="Rui logo">

# Rui

**A fast, simple text editor for macOS, Linux and Windows – built in Rust on GPUI.**

[![Release](https://img.shields.io/github/v/release/jli-software/Rui?style=flat-square&color=94b489&label=release)](https://github.com/jli-software/Rui/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/jli-software/Rui/build.yml?style=flat-square&color=94b489&label=build)](https://github.com/jli-software/Rui/actions/workflows/build.yml)
[![Licence](https://img.shields.io/badge/licence-MIT-94b489?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows-94b489?style=flat-square)](https://github.com/jli-software/Rui/releases/latest)

</div>

![Rui with a PowerShell script open](assets/screenshots/editor.png)

For notes, scripts, logs and config files – open, read, change, done.
Rui is a single native binary drawn on the GPU with GPUI, the UI framework
behind [Zed](https://zed.dev): no browser engine, no IDE.

- **Fast** – first frame in about 130 ms, ~70 MB of memory, a 50 MB log
  opens in a quarter of a second.
- **Simple** – tabs, find and replace, go to line, one search for everything
  (`Cmd/Ctrl+K`).
- **Nothing gets lost** – Rui reopens what was open, unsaved text included.
  New tabs save themselves as notes.
- **Reads what it opens** – PowerShell, Bash and Markdown first, plus Rust,
  Go, Python, C#, JS/TS, JSON, YAML, TOML, XML and more. Encodings
  (UTF-8, BOM, Windows-1252) and line endings survive a save.
- **Beautiful** – eleven themes, light and dark, your own as small TOML files.

English or German, following the system.

## Install

**macOS (Apple Silicon) and Linux (x86_64, aarch64):**

```bash
curl -fsSL https://raw.githubusercontent.com/jli-software/Rui/main/install.sh | bash
```

Uninstall: the same line with `bash -s -- --uninstall` at the end.

**Windows** – from the [latest release](https://github.com/jli-software/Rui/releases/latest):
`rui-setup.exe` (for you, no admin rights), `rui-setup.msi` (all users, for
Intune/GPO: `msiexec /i rui-setup.msi /qn`) or `rui.exe` (portable).

Not code-signed yet: SmartScreen warns once (*More info* → *Run anyway*).

## Files and the terminal

```bash
rui notes.md deploy.ps1   # open as tabs
rui .                     # find files in this folder
```

- **One window:** from the terminal, a double click or *Open with*, files
  open as tabs in the running Rui.
- **Path:** click the file name in the status bar to copy its path;
  right-click it or a tab to show the file in Finder / Explorer.
- **Default app:** Rui appears under *Open with* for text, Markdown,
  PowerShell, shell and config files but never makes itself the default –
  choose *Open with → Rui → Always* once (macOS: *Get Info → Change All*).
  For `.ps1` this means a double click edits instead of running the script.

## Keyboard

`Cmd` on macOS, `Ctrl` on Windows and Linux. `Cmd/Ctrl+K` lists them all.

| Shortcut | Action |
|---|---|
| `Cmd/Ctrl+K` | Search commands and shortcuts |
| `Cmd/Ctrl+O` | Quick Open (`+Shift`: system dialog) |
| `Cmd/Ctrl+N` / `+W` | New / close tab |
| `Cmd/Ctrl+S` / `+Shift+S` | Save / save as |
| `F2` | Rename the file |
| `Cmd/Ctrl+F` / `+G` | Find / go to line |
| `Ctrl+Z` (macOS) / `Alt+Z` | Word wrap |
| `Cmd/Ctrl+I` | Settings |

## Settings and themes

Settings, session and themes live in `~/Library/Application Support/Rui`,
`~/.config/rui` or `%APPDATA%\Rui`; notes in `Documents/Rui` (changeable).
Details: [docs/settings.md](docs/settings.md), [docs/themes.md](docs/themes.md).

![Choosing a theme with live preview](assets/screenshots/themes.png)

## Build

```bash
cargo run -p rui -- file.txt         # run
cargo test --workspace               # test
./scripts/install-from-source.sh     # build and install (macOS, Linux)
```

Workspace: `core/` (files, encodings, settings – no GUI) and `app/` (the
GPUI interface, editor from [gpui-kit](https://crates.io/crates/gpui-kit)).
GitHub Actions builds and test-installs every package on each push; a tag
`v*` publishes a release. Rui 0.6 was a Tauri app; 1.0 is a rewrite.

## Licence

MIT – see [LICENSE](LICENSE).
