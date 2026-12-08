# Rui 1.0 – GPUI prototype (stage 0)

Status: `1.0.0-alpha.1`, branch `gpui`, measured 2026-12-08 on the Mac mini
(M4 Pro, 24 GB, macOS 26, Swiss German layout). Release build
(`lto = "thin"`, `opt-level = 3`).

## What exists

- Cargo workspace: `core/` (`rui-core`, no GUI) and `app/` (`rui`, GPUI via
  `gpui-kit` 0.13). `src-tauri/` is excluded and untouched.
- `core/src/document.rs` is the 0.6.x file layer without Tauri: encoding
  detection and round trip, BOM, line endings, atomic save with conflict
  detection (mtime + SHA-256), symlinks and permissions kept. Its tests run
  against `testdaten/` byte for byte.
- `rui <file>` opens one file in a window with line numbers, tree-sitter
  highlighting (Rust, Markdown, Bash, JSON), undo/redo, clipboard, search
  (all from the editor component). `Cmd+S` / `Ctrl+S` saves through
  `rui-core`. Status bar: file, position, language, encoding, line ending.
- `RUI_VIM=1` turns on the Vim spike (`h j k l i Esc x dd :w :q :wq`).
- Measurement hooks: `RUI_MEASURE=1` (timings), `RUI_QUIT=1` (quit after the
  first frame), `RUI_SCROLL=<px>` (scroll/typing benchmark, then quit).

## Numbers

| | Rui 1.0 prototype (GPUI) | Rui 0.6.2 (Tauri, built locally) |
|---|---|---|
| Start to first frame, empty, warm cache | **~115 ms** (first run after build: 277 ms) | not measured (no frame hook) |
| Processes | **1** | 4 (app + WebKit GPU, WebContent, Networking) |
| RAM idle (RSS) | **66 MB** (phys. footprint 23 MB) | ~204 MB (98 + 58 + 33 + 15) |
| RAM with 50 MB log (footprint) | 144 MB | asks before opening > 25 MB |
| Binary | 18 MB, single file | 6 MB + system WebView (WebView2 on Windows) |
| Open 50 MB log, to first frame | **~270 ms** (read + decode 117 ms) | – |
| Scroll 50 MB log, CPU per frame | avg 0.38 ms, p95 0.40 ms, max 0.68 ms | – |
| Type in 50 MB log, per key incl. frame | avg 0.42 ms, max 1.0 ms | – |
| Type in Rust file (tree-sitter), per key | avg 2.1 ms, max 2.8 ms | – |

Scrolling was measured as CPU time of `Window::draw` (layout, prepaint, paint)
after each scroll step, 600 steps with a jump every 50th step. The screen of
the Mac mini was locked, so macOS delivered no vsync frames; GPU present time
is not included. The budget for 120 Hz is 8 ms, so there is ample headroom.

Two findings already fixed in `core`:

- `chardetng` over a whole 50 MB file took ~3.4 s. Valid UTF-8 is now taken
  as UTF-8 without the detector (pure ASCII therefore counts as UTF-8 instead
  of windows-1252; the bytes are identical).
- The text is no longer held twice (document + rope): 194 → 144 MB.

One finding for stage 1: **soft wrap is expensive for huge files.** With wrap
on, the 50 MB log needs ~2.9 s more before the first frame (the wrap map
measures every line). Wrap is off by default in the prototype; stage 1 should
turn it off automatically above a size threshold or wrap lazily.

## Editor building block: recommendation a) `gpui-kit`

**a) `gpui-kit` 0.13 editor (`gpui-base` `EditorState`, Apache-2.0)** – the
same library family CDM3 0.8 uses. It is a rope (`ropey` 2) editor with
tree-sitter highlighting, line numbers, undo grouping, multi-cursor, search and
replace, folding, soft wrap, IME marked text, and a headless test harness.
Everything Rui needs for stages 1–3 is there; the numbers above come from it
with no tuning.

**b) Own text element on `ropey` + tree-sitter** – full control, but we would
rebuild text shaping per line, virtualised scrolling, selection and mouse
handling, IME (`EntityInputHandler`), undo, clipboard, search and wrap. Zed's
`editor` crate is GPL and off limits; GPUI's Apache example only covers a
single-line input. Estimate: several stages of work before reaching what a)
gives today, with no measurable speed gain to expect.

**Recommendation: a).** Keep our own code in `core/` and in a thin app layer
so that a later switch (or vendoring the editor, which Apache-2.0 allows)
stays possible.

## Risks

- **Pace of `gpui-kit`:** CDM3 started on 0.12 a week ago, now it is 0.13.
  Pin the minor version, upgrade deliberately. GPUI needs Rust 1.100
  (`rust-toolchain.toml`).
- **Key handling:** keys the editor binds (Enter, Backspace, Tab, arrows)
  never reach `capture_key_down`. Modes like Vim must use
  `App::intercept_keystrokes`; it is app-wide, so with several windows the
  handler must check its window.
- **No Alt+letter shortcuts on macOS:** on the Swiss layout ⌥G = `@`,
  ⌥7 = `|` and so on. The current keymap (ours plus gpui-kit's) has none; the
  test `keine_bindung_auf_option_zeichen` guards this. The planned `Alt+Z`
  (wrap) needs another key on the Mac.
- **Not verified by hand yet:** real typing with the Swiss layout (dead keys,
  Option characters, umlauts) and IME. Synthetic key events from the agent
  session were refused by macOS (no accessibility permission). The editor
  routes text through the platform input handler, so the layout should be
  respected, but this needs a manual check (see below).
- **Block cursor:** the editor has no block caret; Vim normal mode would need
  a decoration for it.
- **Binary size:** 18 MB, three times the Tauri binary, though without a
  WebView. Worth checking `opt-level = "s"` and fewer grammars later.

## Vim estimate

The spike is ~190 lines and covers `h j k l i Esc x dd :w :q :wq`; it is
tested headless (`vim_spike_bearbeitet_und_speichert`). The editor API
(`cursor`, `set_selected_range`, `replace`, rope access) is enough to build
on.

A usable Vim mode (counts; motions `w b e 0 ^ $ gg G f t`; operators `d c y`
with motions, `dd yy cc`, `p P`, `u` / `Ctrl+R`, `.`, `r` / `R`, visual and
visual-line, `/ n N`, `:w :q :wq :e :N`, block cursor) is roughly
**1,500–2,500 lines** of own code with tests: one stage of 2–3 sessions.
Rui 0.6.x uses `@replit/codemirror-vim`, so parity with it is more than that;
the list above is what daily use needs.

## Manual checks for Jonas

```bash
cd ~/git/Rui && cp testdaten/utf8-bom.md /tmp/probe.md && cargo run --release -p rui -- /tmp/probe.md
```

1. Type `@ | \ [ ] { }` with ⌥G, ⌥7, ⌥⇧7, ⌥5, ⌥6, ⌥8, ⌥9.
2. Dead keys: `^`+e → ê, `` ` ``+a → à, ⌥^ then e → é, `¨`+u → ü, ⌥N then n → ñ.
3. Umlauts ü ö ä, Cmd+Z / Cmd+Shift+Z, Cmd+C / Cmd+V, Cmd+F.
4. Cmd+S, then `xxd /tmp/probe.md | head -1` still starts with `efbb bf`.
5. Vim: `RUI_VIM=1 cargo run --release -p rui -- /tmp/vim.txt`.
