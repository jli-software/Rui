//! Rui 1.0 – GPUI-Neubau: Start, Tastenbelegung, Messpunkte.

mod languages;
mod theme;
mod view;
mod vim;

use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::component::input::{EditorState, RopeExt as _};
use gpui_kit::*;

pub(crate) use view::Rui;

actions!(rui, [Save, Quit, ToggleVim, ToggleWrap]);

/// Prozessstart (genauer: Beginn von `main`) für die Kaltstart-Messung.
pub(crate) static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

pub(crate) fn epoch_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Auf dem Mac mit Cmd, sonst mit Ctrl. Keine Alt+Buchstabe-Kürzel:
/// Auf der Schweizer Mac-Tastatur sind das Zeichen (⌥G = @).
fn bind_keys(cx: &mut App) {
    let mac = cfg!(target_os = "macos");
    cx.bind_keys([
        KeyBinding::new(if mac { "cmd-s" } else { "ctrl-s" }, Save, Some("Rui")),
        KeyBinding::new(if mac { "cmd-q" } else { "ctrl-q" }, Quit, None),
        // Zeilenumbruch: auf dem Mac Ctrl+Z (Rückgängig ist Cmd+Z, ⌥Z tippt
        // ein Zeichen), sonst Alt+Z wie in 0.6.x.
        KeyBinding::new(if mac { "ctrl-z" } else { "alt-z" }, ToggleWrap, Some("Rui")),
    ]);
}

const BENCH_FRAMES: usize = 600;

/// Messung (nur mit `RUI_SCROLL=<px>`): scrollt 600-mal um `step` Pixel,
/// jeder 50. Schritt springt an eine andere Stelle wie beim Ziehen der
/// Scrollleiste. Gemessen wird die CPU-Zeit von `Window::draw` (Layout,
/// Prepaint, Paint bis zur fertigen Szene), unabhängig von VSync: Auf einem
/// gesperrten oder verdeckten Bildschirm liefert macOS keine Frames.
pub(crate) fn scroll_bench(editor: Entity<EditorState>, step: f64, window: &mut Window, cx: &mut App) {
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
            languages::init();
            theme::init(theme::DEFAULT_THEME, cx);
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
    use super::{Rui, bind_keys, languages, theme, vim};
    use rui_core::document;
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
            languages::init();
            theme::init(theme::DEFAULT_THEME, cx);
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

    #[gpui_kit::test]
    fn sage_theme_ist_aktiv_und_folgt_hell_dunkel(cx: &mut TestAppContext) {
        use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
        let (_dir, _path, rui, cx) = open("# Titel\n", cx);
        cx.update(|_, cx| {
            Theme::change(ThemeMode::Light, None, cx);
            assert_eq!(cx.theme().theme_name().as_ref(), "Sage Light");
            assert_eq!(cx.theme().background, gpui_kit::rgb(0xf5f7f2).into());
            Theme::change(ThemeMode::Dark, None, cx);
            assert_eq!(cx.theme().theme_name().as_ref(), "Sage Dark");
            assert_eq!(cx.theme().background, gpui_kit::rgb(0x1b211c).into());
            // Syntaxfarben kommen aus derselben Palette.
            assert_eq!(
                cx.theme().highlight_theme.style.syntax.style("keyword").unwrap().color,
                Some(gpui_kit::rgb(0xb3a3d1).into())
            );
            // probe.txt → Text, ohne Highlighting.
            assert_eq!(rui.read(cx).language.name, "Text");
        });
    }

    #[gpui_kit::test]
    fn umbruch_umschalten(cx: &mut TestAppContext) {
        let (_dir, _path, rui, cx) = open("eine Zeile\n", cx);
        assert!(cx.update(|_, cx| rui.read(cx).wrap));
        cx.simulate_keystrokes(if cfg!(target_os = "macos") { "ctrl-z" } else { "alt-z" });
        assert!(cx.update(|_, cx| !rui.read(cx).wrap));
        assert_eq!(text(&rui, cx), "eine Zeile\n", "Ctrl+Z darf nicht rückgängig machen");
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
