//! Datei-Grundfunktionen: Neu, Öffnen, Speichern, Speichern unter, die
//! Rückfrage bei ungespeicherten Änderungen und „Gehe zu Zeile“.
//!
//! Pfade wählt der Systemdialog. Die Rückfrage ist ein Dialog im
//! Rui-Fenster (gpui-kit), kein Systemdialog: Er sieht aus wie Rui und
//! hat drei klare Knöpfe.

use std::path::{Path, PathBuf};

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Position, RopeExt as _};
use gpui_kit::*;
use rui_core::document::{self, Document, SavePrecondition};

use crate::view::Rui;
use crate::{GoToLine, NewFile, OpenFile, Quit, Save, SaveAs};

/// Was nach der Rückfrage (oder ohne sie) geschehen soll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum After {
    New,
    Open(PathBuf),
    Quit,
}

/// `"120"`, `"120:5"` oder `"120,5"` → (Zeile, Spalte), beides ab 1.
pub fn parse_line_target(input: &str) -> Option<(u32, u32)> {
    let input = input.trim();
    let (line, col) = match input.split_once([':', ',', ' ']) {
        Some((l, c)) => (l.trim(), c.trim()),
        None => (input, ""),
    };
    let line: u32 = line.parse().ok().filter(|l| *l > 0)?;
    let col: u32 = if col.is_empty() {
        1
    } else {
        col.parse().ok().filter(|c| *c > 0)?
    };
    Some((line, col))
}

impl Rui {
    pub(crate) fn on_new(&mut self, _: &NewFile, window: &mut Window, cx: &mut Context<Self>) {
        self.guard(After::New, window, cx);
    }

    pub(crate) fn on_open(&mut self, _: &OpenFile, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.guard(After::Open(path), window, cx)
            });
        })
        .detach();
    }

    pub(crate) fn on_save(&mut self, _: &Save, window: &mut Window, cx: &mut Context<Self>) {
        self.save_then(None, window, cx);
    }

    pub(crate) fn on_save_as(&mut self, _: &SaveAs, window: &mut Window, cx: &mut Context<Self>) {
        self.save_as_then(None, window, cx);
    }

    pub(crate) fn on_quit(&mut self, _: &Quit, window: &mut Window, cx: &mut Context<Self>) {
        self.guard(After::Quit, window, cx);
    }

    /// Fenster schliessen (roter Knopf, Alt+F4): bei Ungespeichertem erst fragen.
    pub(crate) fn should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.quitting || !self.dirty {
            return true;
        }
        self.guard(After::Quit, window, cx);
        false
    }

    /// Führt `after` aus; bei ungespeicherten Änderungen erst nach Rückfrage.
    pub(crate) fn guard(&mut self, after: After, window: &mut Window, cx: &mut Context<Self>) {
        if self.dirty {
            self.ask_unsaved(after, window, cx);
        } else {
            self.proceed(after, window, cx);
        }
    }

    fn proceed(&mut self, after: After, window: &mut Window, cx: &mut Context<Self>) {
        match after {
            After::New => self.load(None, window, cx),
            After::Open(path) => self.load(Some(path), window, cx),
            After::Quit => {
                self.quitting = true;
                cx.quit();
            }
        }
    }

    /// Die Rückfrage im eigenen Fenster: Speichern, Nicht speichern, Abbrechen.
    fn ask_unsaved(&mut self, after: After, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        let weak = cx.entity().downgrade();
        let name = self.file_name();
        window.open_dialog(cx, move |dialog, _, _| {
            let (save, discard) = (weak.clone(), weak.clone());
            let (after_save, after_discard) = (after.clone(), after.clone());
            dialog
                .title("Ungespeicherte Änderungen")
                .w(px(420.))
                .child(format!(
                    "„{name}“ hat Änderungen, die noch nicht gespeichert sind."
                ))
                .footer(
                    div()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .gap_2()
                        .w_full()
                        .child(
                            div().debug_selector(|| "unsaved-cancel".into()).child(
                                Button::new("unsaved-cancel")
                                    .label("Abbrechen")
                                    .on_click(|_, window, cx| window.close_dialog(cx)),
                            ),
                        )
                        .child(
                            div().debug_selector(|| "unsaved-discard".into()).child(
                                Button::new("unsaved-discard")
                                    .label("Nicht speichern")
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        let after = after_discard.clone();
                                        let _ = discard
                                            .update(cx, |this, cx| this.proceed(after, window, cx));
                                    }),
                            ),
                        )
                        .child(
                            div().debug_selector(|| "unsaved-save".into()).child(
                                Button::new("unsaved-save")
                                    .primary()
                                    .label("Speichern")
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        let after = after_save.clone();
                                        let _ = save.update(cx, |this, cx| {
                                            this.save_then(Some(after), window, cx)
                                        });
                                    }),
                            ),
                        ),
                )
        });
    }

    /// Speichert und führt danach `then` aus. Ohne Dateinamen: Speichern unter.
    fn save_then(&mut self, then: Option<After>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.path.clone() else {
            self.save_as_then(then, window, cx);
            return;
        };
        match self.write_to(&path, cx) {
            Ok(()) => {
                self.message = "Gespeichert".into();
                if let Some(after) = then {
                    self.proceed(after, window, cx);
                }
            }
            Err(e) => self.message = e.into(),
        }
        cx.notify();
    }

    fn save_as_then(&mut self, then: Option<After>, window: &mut Window, cx: &mut Context<Self>) {
        let dir = self
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        let name = match &self.path {
            Some(_) => self.file_name(),
            None => "Unbenannt.txt".into(),
        };
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = rx.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                match this.write_to(&path, cx) {
                    Ok(()) => {
                        this.set_path(path, cx);
                        this.message = "Gespeichert".into();
                        if let Some(after) = then {
                            this.proceed(after, window, cx);
                        }
                    }
                    Err(e) => this.message = e.into(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Neuer Pfad nach „Speichern unter“: Sprache neu erkennen.
    fn set_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let first = self.editor.read(cx).text().slice_line(0).to_string();
        self.language = rui_core::language::detect(Some(&path), &first);
        let id = self.language.id;
        self.editor.update(cx, |s, cx| s.set_highlighter(id, cx));
        self.path = Some(path);
    }

    /// Schreibt über `rui-core` nach `path`: Encoding, BOM und Zeilenende
    /// des Dokuments bleiben erhalten. Am eigenen Pfad werden fremde
    /// Änderungen abgewiesen; ein neuer Pfad (Speichern unter) darf eine
    /// Datei ersetzen, das hat der Systemdialog schon bestätigt.
    pub(crate) fn write_to(&mut self, path: &Path, cx: &App) -> Result<(), String> {
        let content = self.editor.read(cx).text().to_string();
        let same_file = self.path.as_deref() == Some(path);
        let (encoding, bom, line_ending) = match &self.doc {
            Some(d) => (d.encoding.clone(), d.bom, d.line_ending),
            None => (
                "UTF-8".to_string(),
                false,
                document::LineEnding::platform_default(),
            ),
        };
        let precondition = match &self.doc {
            Some(d) if same_file && d.path.is_some() => SavePrecondition::Unchanged {
                version: d.version.clone(),
            },
            _ if path.exists() => SavePrecondition::Any,
            _ => SavePrecondition::Missing,
        };
        let outcome = document::save_file(
            path.to_string_lossy().into(),
            content,
            encoding.clone(),
            bom,
            line_ending,
            precondition,
        )
        .map_err(|e| match e.as_str() {
            "FILE_CHANGED" => "Nicht gespeichert: Die Datei wurde von aussen geändert".to_string(),
            _ => e,
        })?;
        self.doc = Some(Document {
            path: Some(path.to_string_lossy().into()),
            content: String::new(),
            encoding,
            bom,
            line_ending,
            read_only: false,
            mtime_ms: outcome.mtime_ms,
            version: outcome.version,
        });
        self.dirty = false;
        Ok(())
    }

    /// „Gehe zu Zeile“: kleiner Dialog mit einem Feld, Enter springt.
    pub(crate) fn on_go_to_line(
        &mut self,
        _: &GoToLine,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        let pos = self.editor.read(cx).cursor_position();
        let lines = self.editor.read(cx).text().lines_len();
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(format!(
                "Zeile (1–{lines}), auch Zeile:Spalte – jetzt {}",
                pos.line + 1
            ))
        });
        let editor = self.editor.clone();
        let subscription =
            cx.subscribe_in(&input, window, move |this, input, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    let value = input.read(cx).value().to_string();
                    match parse_line_target(&value) {
                        Some((line, col)) => {
                            window.close_dialog(cx);
                            let last = editor.read(cx).text().lines_len().saturating_sub(1) as u32;
                            let target = Position::new((line - 1).min(last), col - 1);
                            editor.update(cx, |s, cx| s.set_cursor_position(target, window, cx));
                            this.go_to_line = None;
                        }
                        None => this.message = format!("Keine Zeilennummer: {value}").into(),
                    }
                    cx.notify();
                }
            });
        self.go_to_line = Some(subscription);
        let focus = std::cell::Cell::new(true);
        let field = input.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            if focus.replace(false) {
                field.read(cx).focus_handle(cx).focus(window, cx);
            }
            dialog
                .title("Gehe zu Zeile")
                .w(px(360.))
                .child(Input::new(&field))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::parse_line_target;

    #[test]
    fn zeilenangaben() {
        assert_eq!(parse_line_target("120"), Some((120, 1)));
        assert_eq!(parse_line_target(" 12:5 "), Some((12, 5)));
        assert_eq!(parse_line_target("12,5"), Some((12, 5)));
        assert_eq!(parse_line_target("0"), None);
        assert_eq!(parse_line_target("abc"), None);
        assert_eq!(parse_line_target("3:x"), None);
    }
}
