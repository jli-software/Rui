<div align="center">

<img src="assets/logo/rui.svg" width="96" height="96" alt="Rui logo">

# Rui

**A fast, simple text editor for macOS, Linux and Windows.**

[![Release](https://img.shields.io/github/v/release/jli-software/Rui?style=flat-square&color=94b489&label=release&include_prereleases)](https://github.com/jli-software/Rui/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/jli-software/Rui/build.yml?style=flat-square&color=94b489&label=build)](https://github.com/jli-software/Rui/actions/workflows/build.yml)
[![Licence](https://img.shields.io/badge/licence-MIT-94b489?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows-94b489?style=flat-square)](https://github.com/jli-software/Rui/releases)

</div>

![Rui with a PowerShell script open](assets/screenshots/editor.png)

Rui opens text files instantly, looks good doing it and stays out of the way.
Notes, scripts, logs and config files – the things you open many times a day
and want to read and change *now*, not after an IDE has woken up.

- **Fast.** One native binary, drawn on the GPU – no browser engine inside.
  First frame after about 130 ms, around 70 MB of memory, a 50 MB log opens
  in a quarter of a second and scrolls smoothly.
- **Simple.** Tabs, find and replace, go to line, one search for everything
  (`Cmd/Ctrl+K`). No IDE: no language server, no debugger, no terminal.
- **Nothing gets lost.** Rui reopens what was open, including text you never
  saved. New tabs save themselves as notes; other files are written only when
  you press `Cmd/Ctrl+S`.
- **Reads what it opens.** PowerShell, Bash and Markdown with care, plus Rust,
  Go, Python, C#, JavaScript, TypeScript, JSON, YAML, TOML, HTML/XML and more.
  Encoding (UTF-8, BOM, Windows-1252 …) and line endings survive a save.
- **Beautiful.** Eleven themes in light and dark, your own themes as small
  TOML files, live preview. On [Omarchy](https://omarchy.org) Rui can follow
  the active system theme.

The interface is in English or German (following the system by default).

## Install

**macOS (Apple Silicon) and Linux (x86_64, aarch64)** – one line, no root:

```bash
curl -fsSL https://raw.githubusercontent.com/jli-software/Rui/main/install.sh | bash
```

On macOS this puts `Rui.app` into Applications, on Linux into your home
directory with a launcher entry. Remove it with the same line and
`bash -s -- --uninstall` at the end.

**Windows** – from [Releases](https://github.com/jli-software/Rui/releases):

| File | What it is |
|---|---|
| `rui-setup.exe` | Setup, for you only – no admin rights needed |
| `rui-setup.msi` | For all users, e.g. via Intune or GPO (`msiexec /i rui-setup.msi /qn`) |
| `rui.exe` | Portable, runs without installing |

There is also a `.dmg` for macOS. Rui is not code-signed yet: Windows
SmartScreen warns on first launch (*More info* → *Run anyway*), and the `.dmg`
needs *System Settings → Privacy & Security → Open Anyway* once. The
`install.sh` way avoids that on macOS.

## In the terminal

```bash
rui notes.md deploy.ps1   # open files as tabs
rui .                     # search the files of this folder
rui --help
```

If Rui is already running, files open as tabs in its window – from the
terminal, a double click or *Open with*. A file that is already open just
comes to the front.

Back the other way: click the file name in the status bar to copy its full
path. Right-click it, or a tab, to show the file in Finder, Explorer or your
file manager.

Every installer sets up the `rui` command. For the portable `rui.exe` or an
app you only dragged into Applications: `Cmd/Ctrl+K` → *Install terminal
command `rui`*.

## Default app for text files

Rui registers for text, Markdown, PowerShell, shell, config and source files,
so it shows up under *Open with*. No system lets an app make itself the
default – choose it once:

- **Windows:** right-click a file → *Open with* → *Choose another app* → Rui →
  *Always*. Or `Cmd/Ctrl+K` → *Make Rui the default app …* opens the default
  apps settings. For `.ps1` this replaces the editor, so a double click
  never runs a script.
- **macOS:** select a file → *Get Info* → *Open with: Rui* → *Change All*.
- **Linux:** in the file manager, or `xdg-mime default rui.desktop text/plain`.

## One search for everything

![Cmd/Ctrl+K: all commands with their shortcuts](assets/screenshots/search.png)

`Cmd/Ctrl+K` finds every command and shows its shortcut, in any word order,
in English or German – and by shortcut, as you type it (`f2`, `ctrl+tab`).
Quick Open (`Cmd/Ctrl+O`) finds files in your notes folder and next to the open
file.

![Quick Open](assets/screenshots/quick-open.png)

## Themes

![Choosing a theme with live preview](assets/screenshots/themes.png)

Sage (the default), Catppuccin, Dracula, Everforest, Gruvbox, Kanagawa, Nord,
One, Rosé Pine, Solarized and Tokyo Night. Light and dark follow the system
unless you pick one. Your own themes are `.toml` files in the `themes` folder
next to `settings.toml` – see [docs/themes.md](docs/themes.md).

![Settings, light](assets/screenshots/settings.png)

## Keyboard

On macOS with `Cmd`, on Windows and Linux with `Ctrl`.

| Shortcut | Action |
|---|---|
| `Cmd/Ctrl+K` | Search commands and shortcuts |
| `Cmd/Ctrl+N` or `+T` | New tab |
| `Cmd/Ctrl+O` | Quick Open |
| `Cmd/Ctrl+Shift+O` | Open (system dialog) |
| `Cmd/Ctrl+S` / `Cmd/Ctrl+Shift+S` | Save / Save as |
| `F2` | Rename the file in its tab |
| `Cmd/Ctrl+W` | Close tab |
| `Ctrl+Tab` / `Cmd/Ctrl+1 … 9` | Next tab / tab by number |
| `Cmd/Ctrl+F` | Find (replace: `Cmd+Shift+F` / `Ctrl+H`) |
| `Cmd/Ctrl+G` | Go to line (`120` or `120:5`) |
| `Ctrl+Z` (macOS) / `Alt+Z` | Word wrap on or off |
| `Cmd/Ctrl+I` | Settings |

## Where Rui keeps things

| | macOS | Linux | Windows |
|---|---|---|---|
| Settings, session, themes | `~/Library/Application Support/Rui` | `~/.config/rui` | `%APPDATA%\Rui` |
| Notes (new tabs) | `Rui` in Documents | `Rui` in Documents | `Rui` in Documents |

The notes folder can be changed in the settings. All options:
[docs/settings.md](docs/settings.md).

## Build

```bash
cargo run -p rui -- file.txt            # run it
cargo test --workspace                  # tests
cargo build --release -p rui            # target/release/rui
./scripts/install-from-source.sh        # build and install (macOS, Linux)
```

Linux needs the usual graphics headers (see `.github/workflows/build.yml`).
The packages are built by GitHub Actions for every push; a tag `v*` publishes
them. Packaging scripts: `scripts/package-{linux,macos}.sh`,
`scripts/package-windows.ps1` (Inno Setup 6 and WiX 5).

Rui is written in Rust on GPUI, the GPU-rendered UI framework from
[Zed](https://zed.dev), with the editor component of
[gpui-kit](https://crates.io/crates/gpui-kit). Rui 0.6 was a Tauri app;
1.0 is a rewrite that kept its file handling, settings and look.

## Licence

MIT – see [LICENSE](LICENSE).
