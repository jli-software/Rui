//! Vim-Spike (Etappe 0): `h j k l`, `i`, `Esc`, `x`, `dd`, `:w`, `:q`.
//!
//! Nur zum Abschätzen des Aufwands. Der Modus sitzt *vor* dem Editor:
//! `App::intercept_keystrokes` sieht jede Taste, bevor GPUI Tastenkürzel
//! auflöst. `capture_key_down` reicht nicht: Tasten, die der Editor selbst
//! belegt (Enter, Backspace, Tab, Pfeile), wären dort schon verbraucht. Im
//! Normal-Modus wird die Taste geschluckt (`stop_propagation`), im
//! Insert-Modus geht sie unverändert an den Editor.

use gpui_kit::component::input::{EditorState, Point, RopeExt as _};
use gpui_kit::*;

use crate::Rui;
use crate::i18n::t;

#[derive(Default, Clone, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Normal,
    Insert,
    Command(String),
}

#[derive(Default)]
pub struct Vim {
    pub mode: Mode,
    pending: Option<char>,
}

impl Vim {
    pub fn label(&self) -> String {
        match &self.mode {
            Mode::Normal => "NORMAL".into(),
            Mode::Insert => "INSERT".into(),
            Mode::Command(cmd) => format!(":{cmd}"),
        }
    }

    pub fn on_keystroke(
        this: &mut Rui,
        ks: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Rui>,
    ) {
        // Während eines Dialogs oder beim Umbenennen gehört die Taste dem Feld.
        if this.vim.is_none()
            || this.renaming.is_some()
            || !this.editor().read(cx).focus_handle(cx).is_focused(window)
        {
            return;
        }
        let editor = this.editor().clone();
        let Some(vim) = this.vim.as_mut() else {
            return;
        };
        // Shortcuts mit Cmd/Ctrl gehören nicht Vim.
        if ks.modifiers.platform || ks.modifiers.control {
            return;
        }
        // `key_char` ist das, was das Tastaturlayout liefert (`:` ist auf
        // der Schweizer Tastatur Shift+.), `key` die physische Taste.
        let ch = ks.key_char.clone().unwrap_or_else(|| ks.key.clone());

        match vim.mode.clone() {
            Mode::Insert => {
                if ks.key == "escape" {
                    vim.mode = Mode::Normal;
                    editor.update(cx, |s, cx| move_by(s, 0, -1, cx));
                    cx.stop_propagation();
                    cx.notify();
                }
            }
            Mode::Command(mut cmd) => {
                cx.stop_propagation();
                match ks.key.as_str() {
                    "escape" => vim.mode = Mode::Normal,
                    "backspace" => {
                        if cmd.pop().is_none() {
                            vim.mode = Mode::Normal;
                        } else {
                            vim.mode = Mode::Command(cmd);
                        }
                    }
                    "enter" => {
                        vim.mode = Mode::Normal;
                        this.run_ex(cmd.trim(), window, cx);
                    }
                    _ => {
                        cmd.push_str(&ch);
                        vim.mode = Mode::Command(cmd);
                    }
                }
                cx.notify();
            }
            Mode::Normal => {
                cx.stop_propagation();
                let pending = vim.pending.take();
                match (pending, ch.as_str()) {
                    (_, "escape") | (_, "\u{1b}") => {}
                    (None, "h") => editor.update(cx, |s, cx| move_by(s, 0, -1, cx)),
                    (None, "l") => editor.update(cx, |s, cx| move_by(s, 0, 1, cx)),
                    (None, "j") => editor.update(cx, |s, cx| move_by(s, 1, 0, cx)),
                    (None, "k") => editor.update(cx, |s, cx| move_by(s, -1, 0, cx)),
                    (None, "i") => vim.mode = Mode::Insert,
                    (None, "x") => editor.update(cx, |s, cx| delete_char(s, window, cx)),
                    (None, "d") => vim.pending = Some('d'),
                    (Some('d'), "d") => editor.update(cx, |s, cx| delete_line(s, window, cx)),
                    (None, ":") => vim.mode = Mode::Command(String::new()),
                    _ => {}
                }
                cx.notify();
            }
        }
    }
}

impl Rui {
    /// `:w`, `:q` (Tab schliessen), `:q!`, `:wq`/`:x`.
    fn run_ex(&mut self, cmd: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.tab().id;
        match cmd {
            "w" => {
                self.message = match self.write(cx) {
                    Ok(()) => t("Saved", "Gespeichert").into(),
                    Err(e) => crate::i18n::error(e).into(),
                }
            }
            "q" if self.tab().dirty && !self.saves_itself(self.active) => {
                self.message = t(
                    "Unsaved changes (:q! discards them)",
                    "Ungespeicherte Änderungen (:q! verwirft sie)",
                )
                .into()
            }
            "q" => self.close_tab(id, window, cx),
            "q!" => self.remove_tab(id, window, cx),
            "wq" | "x" => match self.write(cx) {
                Ok(()) => self.remove_tab(id, window, cx),
                Err(e) => self.message = crate::i18n::error(e).into(),
            },
            other => {
                self.message =
                    format!("{}: {other}", t("Unknown command", "Unbekannter Befehl")).into()
            }
        }
    }

    /// Speichern am eigenen Pfad (für Vims `:w`).
    pub(crate) fn write(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let id = self.tab().id;
        match self.tab().path.clone() {
            Some(path) => {
                crate::tabs::write_tab(self.tab_mut(), &path, cx)?;
                self.schedule_session_save(cx);
                Ok(())
            }
            None if self.saves_itself(self.active) => {
                self.tab_mut().dirty = true;
                self.autosave_now(id, cx)
            }
            None => Err(t(
                "No file name – use Save As",
                "Kein Dateiname – Speichern unter",
            )
            .into()),
        }
    }
}

/// Bewegt den Cursor um Zeilen/Zeichen, Spalte wird auf die Zeile geklemmt.
fn move_by(s: &mut EditorState, rows: isize, chars: isize, cx: &mut Context<EditorState>) {
    let text = s.text().clone();
    let point = text.offset_to_point(s.cursor());
    let row =
        (point.row as isize + rows).clamp(0, text.lines_len().saturating_sub(1) as isize) as usize;
    let line = text.slice_line(row).to_string();
    let line = line.strip_suffix('\r').unwrap_or(&line);
    // Spalte in Zeichen, damit Umlaute als ein Schritt zählen.
    let col_chars = text.slice_line(point.row).to_string()[..point
        .column
        .min(text.slice_line(point.row).to_string().len())]
        .chars()
        .count() as isize;
    let max = line.chars().count().saturating_sub(1) as isize;
    let target = (col_chars + chars).clamp(0, max.max(0)) as usize;
    let byte_col = line
        .char_indices()
        .nth(target)
        .map(|(i, _)| i)
        .unwrap_or(line.len());
    let offset = text.point_to_offset(Point::new(row, byte_col));
    s.set_selected_range(offset..offset, cx);
}

fn delete_char(s: &mut EditorState, window: &mut Window, cx: &mut Context<EditorState>) {
    let text = s.text().clone();
    let cursor = s.cursor();
    let point = text.offset_to_point(cursor);
    let line = text.slice_line(point.row).to_string();
    let Some(c) = line[point.column.min(line.len())..].chars().next() else {
        return;
    };
    if c == '\r' {
        return;
    }
    s.set_selected_range(cursor..cursor + c.len_utf8(), cx);
    s.replace("", window, cx);
}

fn delete_line(s: &mut EditorState, window: &mut Window, cx: &mut Context<EditorState>) {
    let text = s.text().clone();
    let row = text.offset_to_point(s.cursor()).row;
    let mut start = text.line_start_offset(row);
    // `line_end_offset` endet vor dem `\n`; den Umbruch mitnehmen, auf der
    // letzten Zeile stattdessen den davor.
    let mut end = text.line_end_offset(row);
    if end < text.len() {
        end += 1;
    } else if row > 0 {
        start -= 1;
    }
    s.set_selected_range(start..end, cx);
    s.replace("", window, cx);
    let text = s.text().clone();
    let row = row.min(text.lines_len().saturating_sub(1));
    let offset = text.line_start_offset(row);
    s.set_selected_range(offset..offset, cx);
}
