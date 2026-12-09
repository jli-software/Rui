//! Das Fenster: ein Editor, darunter die Statusleiste.
//!
//! Alle Farben kommen aus `cx.theme()` (siehe `theme.rs`).

use std::path::{Path, PathBuf};
use std::time::Instant;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{Editor, EditorState, InputEvent};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rui_core::document::{self, Document, SavePrecondition};
use rui_core::language::{self, Language};

use crate::{START, Save, ToggleWrap, epoch_ms, scroll_bench, theme, vim};

/// Ab dieser Grösse startet eine Datei ohne Zeilenumbruch: Der Umbruch
/// misst jede Zeile, bei 50 MB kostet das ~3 s beim Öffnen.
pub const WRAP_LIMIT_BYTES: usize = 5 * 1024 * 1024;

pub struct Rui {
    pub(crate) editor: Entity<EditorState>,
    pub(crate) path: Option<PathBuf>,
    pub(crate) doc: Option<Document>,
    pub(crate) language: &'static Language,
    pub(crate) dirty: bool,
    /// Zeilenumbruch gewünscht (Einstellung, gilt für alle Dateien).
    pub(crate) wrap_pref: bool,
    /// Zeilenumbruch in dieser Datei tatsächlich an.
    pub(crate) wrap: bool,
    pub(crate) message: SharedString,
    pub(crate) vim: Option<vim::Vim>,
    measured: bool,
    _subscriptions: Vec<Subscription>,
}

/// Liest eine Datei über `rui-core`. Fehlt sie, gibt es ein leeres Dokument.
fn read(path: Option<&Path>) -> (Option<Document>, String, SharedString) {
    match path {
        Some(p) if p.exists() => match document::open_file(p.to_string_lossy().into(), true) {
            Ok(mut doc) => {
                // Den Text nicht doppelt halten: Er lebt ab hier im Rope.
                let content = std::mem::take(&mut doc.content);
                (Some(doc), content, SharedString::default())
            }
            Err(e) => (None, String::new(), e.into()),
        },
        _ => (None, String::new(), SharedString::default()),
    }
}

impl Rui {
    pub fn new(path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let t0 = Instant::now();
        let (doc, content, message) = read(path.as_deref());
        let read_ms = t0.elapsed().as_millis();
        let language = language::detect(path.as_deref(), content.lines().next().unwrap_or(""));
        let wrap_pref = true;
        let wrap = wrap_pref && content.len() <= WRAP_LIMIT_BYTES;
        let t1 = Instant::now();
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(language.id)
                .line_number(true)
                .folding(false)
                .searchable(true)
                .soft_wrap(wrap)
                .default_value(content)
        });
        if std::env::var_os("RUI_MEASURE").is_some() {
            eprintln!(
                "measure read_decode_ms={read_ms} editor_state_ms={}",
                t1.elapsed().as_millis()
            );
        }
        editor.update(cx, |state, cx| state.focus(window, cx));
        let changes = cx.subscribe(&editor, |this: &mut Self, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.dirty = true;
            }
            cx.notify();
        });
        // Hell/Dunkel des Systems live übernehmen.
        let appearance =
            cx.observe_window_appearance(window, |_, window, cx| theme::sync(Some(window), cx));
        let vim = std::env::var_os("RUI_VIM").map(|_| vim::Vim::default());
        // Der Interceptor gilt app-weit. Mit mehreren Fenstern (Etappe 2)
        // muss hier das Fenster verglichen werden.
        let weak = cx.entity().downgrade();
        let intercept = cx.intercept_keystrokes(move |event, window, cx| {
            let _ = weak.update(cx, |this, cx| {
                vim::Vim::on_keystroke(this, &event.keystroke, window, cx)
            });
        });
        Self {
            editor,
            path,
            doc,
            language,
            dirty: false,
            wrap_pref,
            wrap,
            message,
            vim,
            measured: false,
            _subscriptions: vec![changes, appearance, intercept],
        }
    }

    fn save(&mut self, _: &Save, _window: &mut Window, cx: &mut Context<Self>) {
        self.message = match self.write(cx) {
            Ok(()) => "Gespeichert".into(),
            Err(e) => e.into(),
        };
        cx.notify();
    }

    fn toggle_wrap(&mut self, _: &ToggleWrap, window: &mut Window, cx: &mut Context<Self>) {
        self.wrap_pref = !self.wrap;
        self.wrap = self.wrap_pref;
        let wrap = self.wrap;
        self.editor
            .update(cx, |s, cx| s.set_soft_wrap(wrap, window, cx));
        self.message = if wrap { "Zeilenumbruch an" } else { "Zeilenumbruch aus" }.into();
        cx.notify();
    }

    /// Speichert über `rui-core`: Encoding, BOM und Zeilenende der
    /// Originaldatei bleiben erhalten, fremde Änderungen werden abgewiesen.
    pub(crate) fn write(&mut self, cx: &App) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Err("Kein Dateiname".into());
        };
        let content = self.editor.read(cx).text().to_string();
        let (encoding, bom, line_ending, precondition) = match &self.doc {
            Some(d) => (
                d.encoding.clone(),
                d.bom,
                d.line_ending,
                SavePrecondition::Unchanged {
                    version: d.version.clone(),
                },
            ),
            None => (
                "UTF-8".to_string(),
                false,
                document::LineEnding::platform_default(),
                SavePrecondition::Missing,
            ),
        };
        let outcome = document::save_file(
            path.to_string_lossy().into(),
            content,
            encoding.clone(),
            bom,
            line_ending,
            precondition,
        )?;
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

    fn file_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Unbenannt".into())
    }

    fn render_status(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let pos = self.editor.read(cx).cursor_position();
        let (encoding, ending) = match &self.doc {
            Some(d) => (
                format!("{}{}", d.encoding, if d.bom { " BOM" } else { "" }),
                format!("{:?}", d.line_ending).to_uppercase(),
            ),
            None => (
                "UTF-8".into(),
                format!("{:?}", document::LineEnding::platform_default()).to_uppercase(),
            ),
        };
        let item = |text: String| div().flex_none().child(text);
        let left = h_row()
            .min_w_0()
            .overflow_hidden()
            .when_some(self.vim.as_ref(), |row, vim| {
                row.child(
                    div()
                        .flex_none()
                        .px_1()
                        .rounded_sm()
                        .bg(theme.primary)
                        .text_color(theme.primary_foreground)
                        .child(vim.label()),
                )
            })
            .child(
                div()
                    .flex_none()
                    .w(px(10.))
                    .text_color(theme.primary)
                    .child(if self.dirty { "●" } else { "" }),
            )
            .child(
                div()
                    .flex_none()
                    .max_w(px(260.))
                    .overflow_hidden()
                    .text_ellipsis()
                    .text_color(if self.dirty { theme.primary } else { theme.foreground })
                    .child(self.file_name()),
            )
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(self.message.clone()),
            );
        let right = h_row()
            .flex_none()
            .child(item(format!("Zeile {}, Spalte {}", pos.line + 1, pos.character + 1)))
            .child(item(self.language.name.to_string()))
            .child(item(encoding))
            .child(item(ending))
            .when(!self.wrap, |row| row.child(item("Kein Umbruch".into())));
        h_row()
            .flex_none()
            .justify_between()
            .h(px(26.))
            .px_3()
            .gap_3()
            .border_t_1()
            .border_color(theme.status_bar_border)
            .bg(theme.status_bar)
            .text_color(theme.muted_foreground)
            .text_xs()
            .whitespace_nowrap()
            .child(left)
            .child(right)
    }
}

/// Eine Zeile mit Abstand, vertikal mittig.
fn h_row() -> Div {
    div().flex().flex_row().items_center().gap_2()
}

impl Render for Rui {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.measured && std::env::var_os("RUI_MEASURE").is_some() {
            self.measured = true;
            let editor = self.editor.clone();
            window.on_next_frame(move |window, cx| {
                let start = START.get().map(|s| s.elapsed().as_millis()).unwrap_or(0);
                eprintln!(
                    "measure first_frame_ms={start} first_frame_epoch_ms={}",
                    epoch_ms()
                );
                if let Some(step) = std::env::var("RUI_SCROLL")
                    .ok()
                    .and_then(|v| v.parse().ok())
                {
                    scroll_bench(editor, step, window, cx);
                } else if std::env::var_os("RUI_QUIT").is_some() {
                    cx.quit();
                }
            });
        }
        let theme = cx.theme();
        div()
            .id("rui")
            .key_context("Rui")
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_action(cx.listener(Self::save))
            .on_action(cx.listener(Self::toggle_wrap))
            .on_action(cx.listener(|_, _: &crate::Quit, _, cx| cx.quit()))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(Editor::new(&self.editor).bordered(false).h_full()),
            )
            .child(self.render_status(cx))
    }
}
