# Themes (Rui 1.0)

A theme is one TOML file with a name and a `[light]` and/or `[dark]`
palette. Every role is a hex colour (`#rgb`, `#rrggbb`, `#rrggbbaa`). Rui
maps the palette onto gpui-kit's theme (UI and syntax) in
`app/src/theme.rs`; nothing else in the app names a colour.

## Choosing a theme

- `Cmd/Ctrl+K` → "Choose theme …": every highlighted line is shown at once,
  `Enter` keeps it, `Escape` goes back.
- Light or dark follows the system unless `appearance = "light"` or
  `"dark"` is set. A theme with only one variant (Nord, Dracula) always
  shows that one.
- Everything is stored in `settings.toml` in the config folder (macOS
  `~/Library/Application Support/Rui`, Linux `~/.config/rui`, Windows
  `%APPDATA%\Rui`), only the values that differ from the defaults.

## Built-in themes

All MIT-licensed; the colours come from the originals and are mapped onto
Rui's roles. Author and source are in each file (`core/themes/`).

| Theme | Variants | Source |
|---|---|---|
| Sage (default) | light, dark | Rui 0.6.x |
| Catppuccin | Latte, Mocha | catppuccin/catppuccin |
| Dracula | dark | draculatheme.com |
| Everforest | light, dark (medium) | sainnhe/everforest |
| Gruvbox | light, dark | morhetz/gruvbox |
| Kanagawa | Lotus, Wave | rebelot/kanagawa.nvim |
| Nord | dark | nordtheme.com |
| One | Atom One Light, One Dark | atom/atom |
| Rosé Pine | Dawn, Main | rosepinetheme.com |
| Solarized | light, dark | Ethan Schoonover |
| Tokyo Night | Light, Night | enkia/tokyo-night-vscode-theme |

## Own themes

Put a `.toml` file into `themes/` inside the config folder. Rui picks it up
while running (checked every 1.5 s) – edit, save, look. A theme with the
name of a built-in one replaces it, so you can adjust Sage. A broken file
is skipped; the others still load.

## Omarchy

On Omarchy (Linux) the theme **Omarchy** appears in the list. It reads the
active Omarchy theme (`~/.local/state/omarchy/current/theme.name` →
`colors.toml`) and follows every theme switch live. Syntax colours are
taken as the theme means them; UI colours are checked against their
background and nudged until they are readable (same rules as 0.6.x).

## Roles

| Role | Used for |
|---|---|
| `bg` | text area, active tab |
| `surface` | bars: status bar, tab bar, title bar |
| `surface_raised` | dialogs, popups, lists |
| `border` | borders and dividers |
| `text`, `muted` | normal and subdued text |
| `accent`, `accent_text` | unsaved marker, primary buttons, caret, focus |
| `selection`, `active_line` | editor selection and current line |
| `gutter`, `gutter_active` | line numbers |
| `danger` | errors, destructive actions |
| `keyword`, `string`, `number`, `comment`, `func`, `builtin`, `operator`, `meta`, `type`, `variable`, `heading`, `link`, `invalid` | syntax |

Syntax mapping highlights (full table in `theme_config`): functions and
PowerShell cmdlets use `func`; `$variables` and `self` use `builtin`;
PowerShell `-Parameters` and Bash `-options` use `type`; brackets and
delimiters use `muted`; Markdown headings use `heading` in semi-bold.

## Adding a built-in theme

1. Copy `core/themes/sage.toml`, change `name`, `author`, `license` and the
   colours. Only themes with a licence that allows it (MIT, Apache, …).
2. Add it to `BUILTIN` in `core/src/theme.rs`.
3. `cargo test`: `eingebaute_themes_sind_gueltig` checks every role and the
   contrast of text on background (4.5:1), muted text on bars (3:1) and text
   on the accent (3:1).
