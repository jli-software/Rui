//! Rui 1.0 – Prototyp (Etappe 0): ein Fenster, eine Datei, Messpunkte.

mod vim;

use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::component::input::{Editor, EditorState, InputEvent, RopeExt as _};
use gpui_kit::*;
use rui_core::document::{self, Document, SavePrecondition};

actions!(rui, [Save, Quit, ToggleVim]);

/// Prozessstart (genauer: Beginn von `main`) für die Kaltstart-Messung.
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

fn epoch_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Sprache für das Highlighting aus der Dateiendung.
fn language_for(path: Option<&PathBuf>) -> &'static str {
    match path
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("rs") => "rust",
        Some("md" | "markdown") => "markdown",
        Some("sh" | "bash" | "zsh") => "bash",
        Some("json") => "json",
        _ => "text",
    }
}

struct Rui {
    editor: Entity<EditorState>,
    path: Option<PathBuf>,
    doc: Option<Document>,
    language: &'static str,
    dirty: bool,
    message: SharedString,
    vim: Option<vim::Vim>,
    measured: bool,
    _subscriptions: [Subscription; 2],
}

impl Rui {
    fn new(path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let t0 = Instant::now();
        let (doc, message) = match &path {
            Some(p) if p.exists() => match document::open_file(p.to_string_lossy().into(), true) {
                Ok(doc) => (Some(doc), SharedString::default()),
                Err(e) => (None, e.into()),
            },
            _ => (None, SharedString::default()),
        };
        let read_ms = t0.elapsed().as_millis();
        let language = language_for(path.as_ref());
        let mut doc = doc;
        // Den Text nicht doppelt halten: Er lebt ab hier im Rope des Editors.
        let content = doc
            .as_mut()
            .map(|d| std::mem::take(&mut d.content))
            .unwrap_or_default();
        let t1 = Instant::now();
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(language)
                .line_number(true)
                .folding(false)
                .searchable(true)
                .soft_wrap(false)
                .default_value(content)
        });
        if std::env::var_os("RUI_MEASURE").is_some() {
            eprintln!(
                "measure read_decode_ms={read_ms} editor_state_ms={}",
                t1.elapsed().as_millis()
            );
        }
        editor.update(cx, |state, cx| state.focus(window, cx));
        let subscription = cx.subscribe(&editor, |this: &mut Self, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.dirty = true;
            }
            cx.notify();
        });
        let vim = std::env::var_os("RUI_VIM").map(|_| vim::Vim::default());
        // Prototyp: ein Fenster. Mit mehreren Fenstern muss hier das
        // Fenster verglichen werden, der Interceptor gilt app-weit.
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
            message,
            vim,
            measured: false,
            _subscriptions: [subscription, intercept],
        }
    }

    fn save(&mut self, _: &Save, _window: &mut Window, cx: &mut Context<Self>) {
        self.message = match self.write(cx) {
            Ok(()) => "Gespeichert".into(),
            Err(e) => e.into(),
        };
        cx.notify();
    }

    /// Speichert über `rui-core`: Encoding, BOM und Zeilenende der
    /// Originaldatei bleiben erhalten, fremde Änderungen werden abgewiesen.
    pub(crate) fn write(&mut self, cx: &App) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Err("Kein Dateiname (Speichern unter folgt in Etappe 1)".into());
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
            content.clone(),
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

    fn status(&self, cx: &App) -> String {
        let pos = self.editor.read(cx).cursor_position();
        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Unbenannt".into());
        let (enc, ending) = match &self.doc {
            Some(d) => (
                format!("{}{}", d.encoding, if d.bom { " BOM" } else { "" }),
                format!("{:?}", d.line_ending).to_uppercase(),
            ),
            None => ("UTF-8".into(), "LF".into()),
        };
        let vim = self
            .vim
            .as_ref()
            .map(|v| format!("{}   ", v.label()))
            .unwrap_or_default();
        format!(
            "{vim}{name}{}   Zeile {}, Spalte {}   {}   {enc}   {ending}   {}",
            if self.dirty { " ●" } else { "" },
            pos.line + 1,
            pos.character + 1,
            self.language,
            self.message
        )
    }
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
        let status = self.status(cx);
        div()
            .id("rui")
            .key_context("Rui")
            .size_full()
            .flex()
            .flex_col()
            .on_action(cx.listener(Self::save))
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(Editor::new(&self.editor).bordered(false).h_full()),
            )
            .child(div().flex_none().px_3().py_1().text_xs().child(status))
    }
}

/// Auf dem Mac mit Cmd, sonst mit Ctrl. Keine Alt+Buchstabe-Kürzel:
/// Auf der Schweizer Mac-Tastatur sind das Zeichen (⌥G = @).
fn bind_keys(cx: &mut App) {
    let mac = cfg!(target_os = "macos");
    cx.bind_keys([
        KeyBinding::new(if mac { "cmd-s" } else { "ctrl-s" }, Save, Some("Rui")),
        KeyBinding::new(if mac { "cmd-q" } else { "ctrl-q" }, Quit, None),
    ]);
}

const BENCH_FRAMES: usize = 600;

/// Messung (nur mit `RUI_SCROLL=<px>`): scrollt 600-mal um `step` Pixel,
/// jeder 50. Schritt springt an eine andere Stelle wie beim Ziehen der
/// Scrollleiste. Gemessen wird die CPU-Zeit von `Window::draw` (Layout,
/// Prepaint, Paint bis zur fertigen Szene), unabhängig von VSync: Auf einem
/// gesperrten oder verdeckten Bildschirm liefert macOS keine Frames.
fn scroll_bench(editor: Entity<EditorState>, step: f64, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            let mut times = Vec::with_capacity(BENCH_FRAMES);
            for n in 0..BENCH_FRAMES {
                let _ = cx.update(|window, cx| {
                    editor.update(cx, |s, cx| {
                        if n % 50 == 0 {
                            let h = s.content_height_f64();
                            let pseudo = ((n as f64 * 0.618_033_988_7).fract()) * h;
                            s.set_scroll_y_f64(-pseudo, cx);
                        } else {
                            s.scroll_by_y_f64(-step, cx);
                        }
                    });
                    window.refresh();
                    let t = Instant::now();
                    window.draw(cx).clear(cx);
                    times.push(t.elapsed().as_secs_f64() * 1000.0);
                });
            }
            // Tippen: 100 Zeichen in der Mitte der Datei, jeweils mit Frame.
            let mut typing = Vec::with_capacity(100);
            let _ = cx.update(|_, cx| {
                editor.update(cx, |s, cx| {
                    let mid = s.text().line_start_offset(s.text().lines_len() / 2);
                    s.set_selected_range(mid..mid, cx);
                })
            });
            for _ in 0..100 {
                let _ = cx.update(|window, cx| {
                    let t = Instant::now();
                    editor.update(cx, |s, cx| s.insert("x", window, cx));
                    window.draw(cx).clear(cx);
                    typing.push(t.elapsed().as_secs_f64() * 1000.0);
                });
            }
            typing.sort_by(f64::total_cmp);
            eprintln!(
                "measure typing keys={} avg_ms={:.2} p95_ms={:.2} max_ms={:.2}",
                typing.len(),
                typing.iter().sum::<f64>() / typing.len() as f64,
                typing[typing.len() * 95 / 100],
                typing[typing.len() - 1]
            );
            let _ = cx.update(|_, cx| {
                times.sort_by(f64::total_cmp);
                let avg = times.iter().sum::<f64>() / times.len() as f64;
                let p95 = times[times.len() * 95 / 100];
                let max = times[times.len() - 1];
                let over = times.iter().filter(|t| **t > 8.0).count();
                let y = editor.read(cx).scroll_y_f64();
                eprintln!(
                    "measure draw frames={} avg_ms={avg:.2} p95_ms={p95:.2} max_ms={max:.2} over_8ms={over} final_y={y:.0}",
                    times.len()
                );
                cx.quit();
            });
        })
        .detach();
}

fn main() {
    START.get_or_init(Instant::now);
    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .map(|p| std::path::absolute(&p).unwrap_or(p));

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            let title: SharedString = path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| format!("{} – Rui", n.to_string_lossy()))
                .unwrap_or_else(|| "Rui".into())
                .into();
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some(title),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1000.), px(700.)),
                    cx,
                ))),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| Rui::new(path, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

#[cfg(test)]
mod tests {
    // Kein `use super::*`: der Glob aus `gpui_kit::*` brächte GPUIs
    // `test`-Makro mit und überdeckte Rusts `#[test]`.
    use super::{Rui, bind_keys, document, vim};
    use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext};
    use std::path::PathBuf;

    fn open<'a>(
        text: &str,
        cx: &'a mut TestAppContext,
    ) -> (
        tempfile::TempDir,
        PathBuf,
        Entity<Rui>,
        &'a mut VisualTestContext,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("probe.txt");
        std::fs::write(&path, text).unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
        });
        let mut rui = None;
        let p = path.clone();
        let (_, vcx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| {
                let mut r = Rui::new(Some(p), window, cx);
                r.vim = Some(vim::Vim::default());
                r
            });
            rui = Some(view.clone());
            gpui_kit::base::Root::new(view, window, cx)
        });
        (dir, path, rui.unwrap(), vcx)
    }

    fn text(rui: &Entity<Rui>, cx: &mut VisualTestContext) -> String {
        cx.update(|_, cx| rui.read(cx).editor.read(cx).text().to_string())
    }

    #[gpui_kit::test]
    fn vim_spike_bearbeitet_und_speichert(cx: &mut TestAppContext) {
        let (_dir, path, rui, cx) = open("eins\nzwei\ndrei\n", cx);
        cx.run_until_parked();

        cx.simulate_keystrokes("j x");
        assert_eq!(text(&rui, cx), "eins\nwei\ndrei\n");
        cx.simulate_keystrokes("d d");
        assert_eq!(text(&rui, cx), "eins\ndrei\n");
        cx.simulate_keystrokes("i");
        cx.simulate_input("X");
        cx.simulate_keystrokes("escape");
        assert_eq!(text(&rui, cx), "eins\nXdrei\n");
        cx.simulate_keystrokes("k l l x");
        assert_eq!(text(&rui, cx), "eis\nXdrei\n");
        // Im Normal-Modus fügen Buchstaben nichts ein.
        cx.simulate_keystrokes("q z");
        assert_eq!(text(&rui, cx), "eis\nXdrei\n");
        cx.simulate_keystrokes(": w enter");
        cx.run_until_parked();
        let (label, message) = cx.update(|_, cx| {
            let r = rui.read(cx);
            (r.vim.as_ref().unwrap().label(), r.message.clone())
        });
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "eis\nXdrei\n",
            "vim={label} message={message}"
        );
    }

    #[gpui_kit::test]
    fn speichern_behaelt_encoding_und_zeilenende(cx: &mut TestAppContext) {
        let original: &[u8] = b"Gr\xfcezi\r\nZ\xfcrich\r\n";
        let (_dir, path, rui, cx) = open("", cx);
        std::fs::write(&path, original).unwrap();
        // Neu laden mit windows-1252/CRLF.
        cx.update(|window, cx| {
            rui.update(cx, |r, cx| {
                let doc = document::open_file(path.to_string_lossy().into(), true).unwrap();
                let content = doc.content.clone();
                r.doc = Some(doc);
                r.vim = None;
                r.editor
                    .update(cx, |s, cx| s.set_value(content, window, cx));
            })
        });
        cx.simulate_input("Hoi ");
        cx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-s"
        } else {
            "ctrl-s"
        });
        cx.run_until_parked();
        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"Hoi Gr\xfcezi\r\nZ\xfcrich\r\n"
        );
    }

    /// Schweizer Mac-Tastatur: ⌥G = @, ⌥7 = |, ⌥5 = [ … Eine Bindung auf
    /// Alt+Zeichen (ohne Cmd/Ctrl) würde das Zeichen schlucken. Prüft die
    /// gesamte Keymap, also auch die von gpui-kit.
    #[cfg(target_os = "macos")]
    #[gpui_kit::test]
    fn keine_bindung_auf_option_zeichen(cx: &mut TestAppContext) {
        let offending = cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            keymap
                .bindings()
                .flat_map(|b| b.keystrokes().iter())
                .filter(|ks| {
                    let m = ks.modifiers();
                    m.alt && !m.platform && !m.control && ks.key().chars().count() == 1
                })
                .map(|ks| format!("{:?}", ks.inner()))
                .collect::<Vec<_>>()
        });
        assert!(offending.is_empty(), "Alt+Zeichen belegt: {offending:?}");
    }
}
