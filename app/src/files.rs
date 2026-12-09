//! Datei-Grundfunktionen: Neu, Öffnen, Speichern, Speichern unter,
//! Beenden, die Rückfrage bei ungespeicherten Änderungen und „Gehe zu Zeile“.
//!
//! Pfade wählt der Systemdialog. Die Rückfrage ist ein Dialog im
//! Rui-Fenster (gpui-kit), kein Systemdialog: Er sieht aus wie Rui und
//! hat drei klare Knöpfe.

use std::path::Path;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Position, RopeExt as _};
use gpui_kit::*;

use crate::i18n::t;
use crate::tabs::{redetect, write_tab};
use crate::view::Rui;
use crate::{GoToLine, NewFile, OpenFile, Quit, Save, SaveAs};

/// Was nach der Rückfrage (oder ohne sie) geschehen soll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum After {
    /// Den Tab schliessen.
    Close(u64),
    /// Rui beenden.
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
        self.new_tab(window, cx);
    }

    pub(crate) fn on_open(&mut self, _: &OpenFile, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                for path in paths {
                    this.open_path(path, window, cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn on_save(&mut self, _: &Save, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.tab().id;
        self.save_then(id, None, window, cx);
    }

    pub(crate) fn on_save_as(&mut self, _: &SaveAs, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.tab().id;
        self.save_as_then(id, None, window, cx);
    }

    pub(crate) fn on_quit(&mut self, _: &Quit, window: &mut Window, cx: &mut Context<Self>) {
        self.try_quit(window, cx);
    }

    /// Fenster schliessen (roter Knopf, Alt+F4) wie Beenden.
    pub(crate) fn should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.quitting {
            return true;
        }
        self.try_quit(window, cx);
        self.quitting
    }

    /// Beenden ohne Rückfrage: Notizen sind gespeichert, alles andere
    /// steht in der Sitzung. Nur wenn die Sitzung nicht geschrieben werden
    /// konnte, fragt Rui – sonst ginge Ungespeichertes verloren.
    pub(crate) fn try_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.prepare_quit(cx) {
            Ok(()) => self.proceed(After::Quit, window, cx),
            Err(e) => {
                self.message =
                    format!("{}: {e}", t("Session not saved", "Sitzung nicht gesichert")).into();
                let dirty = self.tabs.iter().position(|t| t.dirty);
                match dirty {
                    Some(ix) => {
                        self.activate(ix, window, cx);
                        self.ask_unsaved(After::Quit, window, cx);
                    }
                    None => self.proceed(After::Quit, window, cx),
                }
            }
        }
    }

    pub(crate) fn proceed(&mut self, after: After, window: &mut Window, cx: &mut Context<Self>) {
        match after {
            After::Close(id) => self.remove_tab(id, window, cx),
            After::Quit => {
                self.quitting = true;
                cx.quit();
            }
        }
    }

    /// Die Rückfrage im eigenen Fenster für den aktiven Tab: Speichern,
    /// Nicht speichern, Abbrechen.
    pub(crate) fn ask_unsaved(
        &mut self,
        after: After,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        let weak = cx.entity().downgrade();
        let name = self.tab().file_name();
        let id = self.tab().id;
        window.open_dialog(cx, move |dialog, _, _| {
            let (save, discard) = (weak.clone(), weak.clone());
            let (after_save, after_discard) = (after.clone(), after.clone());
            dialog
                .title(t("Unsaved changes", "Ungespeicherte Änderungen"))
                .w(px(420.))
                .child(match crate::i18n::get() {
                    crate::i18n::Lang::En => {
                        format!("“{name}” has changes that are not saved yet.")
                    }
                    crate::i18n::Lang::De => {
                        format!("„{name}“ hat Änderungen, die noch nicht gespeichert sind.")
                    }
                })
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
                                    .label(t("Cancel", "Abbrechen"))
                                    .on_click(|_, window, cx| window.close_dialog(cx)),
                            ),
                        )
                        .child(
                            div().debug_selector(|| "unsaved-discard".into()).child(
                                Button::new("unsaved-discard")
                                    .label(t("Don’t save", "Nicht speichern"))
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
                                    .label(t("Save", "Speichern"))
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        let after = after_save.clone();
                                        let _ = save.update(cx, |this, cx| {
                                            this.save_then(id, Some(after), window, cx)
                                        });
                                    }),
                            ),
                        ),
                )
        });
    }

    /// Speichert den Tab `id` und führt danach `then` aus. Ohne Dateinamen:
    /// als Notiz in den Notizen-Ordner (eigener Name: Umbenennen oder
    /// Speichern unter).
    pub(crate) fn save_then(
        &mut self,
        id: u64,
        then: Option<After>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.index_of(id) else {
            return;
        };
        let result = match self.tabs[ix].path.clone() {
            Some(path) => write_tab(&mut self.tabs[ix], &path, cx),
            None => {
                // Auch ein leerer Tab wird auf Wunsch gespeichert.
                self.tabs[ix].dirty = true;
                if self.tabs[ix]
                    .editor
                    .read(cx)
                    .text()
                    .to_string()
                    .trim()
                    .is_empty()
                {
                    self.save_as_then(id, then, window, cx);
                    return;
                }
                self.autosave_now(id, cx)
            }
        };
        match result {
            Ok(()) => {
                self.message = t("Saved", "Gespeichert").into();
                self.schedule_session_save(cx);
                if let Some(after) = then {
                    self.proceed(after, window, cx);
                }
            }
            Err(e) => self.message = crate::i18n::error(e).into(),
        }
        cx.notify();
    }

    pub(crate) fn save_as_then(
        &mut self,
        id: u64,
        then: Option<After>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.index_of(id) else {
            return;
        };
        let tab = &self.tabs[ix];
        let dir = tab
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.paths.notes_dir.clone());
        let name = match &tab.path {
            Some(_) => tab.file_name(),
            None => format!("{}.txt", t("Untitled", "Unbenannt")),
        };
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = rx.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(ix) = this.index_of(id) else {
                    return;
                };
                let tab = &mut this.tabs[ix];
                match write_tab(tab, &path, cx) {
                    Ok(()) => {
                        tab.path = Some(path);
                        redetect(tab, cx);
                        this.message = t("Saved", "Gespeichert").into();
                        this.schedule_session_save(cx);
                        if let Some(after) = then {
                            this.proceed(after, window, cx);
                        }
                    }
                    Err(e) => this.message = crate::i18n::error(e).into(),
                }
                cx.notify();
            });
        })
        .detach();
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
        let pos = self.editor().read(cx).cursor_position();
        let lines = self.editor().read(cx).text().lines_len();
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(format!(
                "{} (1–{lines}), {} – {} {}",
                t("Line", "Zeile"),
                t("or line:column", "auch Zeile:Spalte"),
                t("now", "jetzt"),
                pos.line + 1
            ))
        });
        let editor = self.editor().clone();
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
                        None => {
                            this.message =
                                format!("{}: {value}", t("Not a line number", "Keine Zeilennummer"))
                                    .into()
                        }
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
                .title(t("Go to line", "Gehe zu Zeile"))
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
