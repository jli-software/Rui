# Settings (Rui 1.0)

Open with `Cmd/Ctrl+I` (macOS also `Cmd+,`), the gear in the status bar or
`Cmd/Ctrl+K` → "Settings". Every change applies and is saved at once.

The file is `settings.toml` in the config folder:

| OS | Config folder |
|---|---|
| macOS | `~/Library/Application Support/Rui` |
| Linux | `~/.config/rui` |
| Windows | `%APPDATA%\Rui` |

Only values that differ from the defaults are written, so new defaults
reach existing installs. Unknown keys are kept. A broken file falls back to
the defaults, shows a message in the status bar and stays untouched until
a setting is changed.

| Key | Default | Values |
|---|---|---|
| `language` | `"auto"` | `"auto"` (system language), `"en"`, `"de"` |
| `decoration` | `"auto"` | `"auto"`, `"native"`, `"custom"`, `"none"` – after restart |
| `theme` | `"Sage"` | name of a built-in or own theme, `"Omarchy"` |
| `appearance` | `"system"` | `"system"`, `"light"`, `"dark"` |
| `font_family` | `""` | name of an installed font; empty = Rui's default |
| `font_size` | `14` | 8 – 40 |
| `line_numbers` | `true` | |
| `word_wrap` | `true` | files over 5 MB open without wrap |
| `tab_size` | `4` | 1 – 16 |
| `insert_spaces` | `true` | Tab key inserts spaces |
| `notes_folder` | – | folder for untitled tabs; unset = notes folder of 0.6.x, else `Documents/Rui` |
| `note_extension` | `"md"` | `"md"`, `"txt"` |

Environment variables override for a single run: `RUI_CONFIG_DIR`,
`RUI_NOTES_DIR`, `RUI_DECORATION`, `RUI_APPEARANCE`.

Window frame with `auto`: macOS system title bar; Windows Rui's own title
bar; Linux tiling compositors (Hyprland, Sway, Omarchy) no frame; other
Linux desktops the system title bar, or Rui's own if the compositor
refuses it (GNOME on Wayland).
