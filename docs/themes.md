# Themes (Rui 1.0)

A theme is one TOML file in `core/themes/` with a name and a `[light]`
and/or `[dark]` palette. Every role is a hex colour (`#rgb`, `#rrggbb`,
`#rrggbbaa`). Rui maps the palette onto gpui-kit's theme (UI and syntax) in
`app/src/theme.rs`; nothing else in the app names a colour.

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

## Adding a theme

1. Copy `core/themes/sage.toml`, change `name`, `author`, `license` and the
   colours. Only themes with a licence that allows it (MIT, Apache, …).
2. Add it to `BUILTIN` in `core/src/theme.rs`.
3. `cargo test`: `eingebaute_themes_sind_gueltig` checks every role and the
   contrast of text on background (4.5:1), muted text on bars (3:1) and text
   on the accent (3:1).

Loading themes from the config folder, switching themes live and the
Omarchy theme follow in stage 3.
