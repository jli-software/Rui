# README screenshots

| File | Shows |
|---|---|
| `editor.png` | Hero image: a PowerShell script in three tabs, Sage dark |
| `light.png` | Markdown in Sage light |
| `search.png` | `Cmd/Ctrl+K`: commands with their shortcuts |
| `quick-open.png` | Quick Open over the `sample/` folder |
| `themes.png` | The theme picker |
| `settings.png` | The settings dialog, light |

The files visible in the screenshots live under `sample/`. They are generic
and contain no real names, paths or host names.

## Capture

Rui renders them itself, without a screen (works on a locked Mac too):

```bash
cargo build -p rui --features screenshot
S=assets/screenshots/sample
C=$(mktemp -d); echo 'language = "en"' > $C/settings.toml
RUI_CONFIG_DIR=$C RUI_NOTES_DIR=$PWD/$S RUI_APPEARANCE=dark \
  RUI_SCREENSHOT=assets/screenshots/editor.png \
  target/debug/rui $S/config.toml $S/release-notes.md $S/Sync-UserProfiles.ps1
```

`RUI_APPEARANCE=light|dark`, `RUI_SHOT_ACTION=search|quickopen|theme|settings|unsaved|goto|rename`
opens a dialog before the capture. Screenshot runs never touch the real
session and never forward to a running Rui.
