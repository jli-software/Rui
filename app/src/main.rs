//! Rui 1.0 – GPUI-Neubau: Start, Aktionen, Messpunkte.

// Windows: Release-Builds ohne Konsolenfenster daneben.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod commands;
mod decoration;
mod files;
mod i18n;
mod instance;
mod languages;
mod palette;
mod prefs;
mod reveal;
#[cfg(feature = "screenshot")]
mod screenshot;
mod settings;
mod tabs;
mod theme;
mod view;
mod vim;

use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::component::input::{EditorState, RopeExt as _};
use gpui_kit::*;
use rui_core::cli;
use rui_core::session::Paths;

pub(crate) use commands::bind_keys;
pub(crate) use view::Rui;

actions!(
    rui,
    [
        NewFile,
        OpenFile,
        QuickOpen,
        ShowSearch,
        Save,
        SaveAs,
        CloseTab,
        RenameTab,
        NextTab,
        PrevTab,
        GoToLine,
        Quit,
        ToggleVim,
        ToggleWrap,
        SelectTheme,
        OpenSettings,
        InstallCli,
        UninstallCli,
        DefaultApp,
        CopyPath,
        RevealInFileManager
    ]
);

/// `Cmd/Ctrl+1 … 9`: zum Tab an dieser Stelle, 9 = letzter.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = rui, no_json)]
pub struct ActivateTab(pub usize);

/// Prozessstart (genauer: Beginn von `main`) für die Kaltstart-Messung.
pub(crate) static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

pub(crate) fn epoch_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

const BENCH_FRAMES: usize = 600;

/// Messung (nur mit `RUI_SCROLL=<px>`): scrollt 600-mal um `step` Pixel,
/// jeder 50. Schritt springt an eine andere Stelle wie beim Ziehen der
/// Scrollleiste. Gemessen wird die CPU-Zeit von `Window::draw` (Layout,
/// Prepaint, Paint bis zur fertigen Szene), unabhängig von VSync: Auf einem
/// gesperrten oder verdeckten Bildschirm liefert macOS keine Frames.
pub(crate) fn scroll_bench(
    editor: Entity<EditorState>,
    step: f64,
    window: &mut Window,
    cx: &mut App,
) {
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
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (open, foreground) = match cli::parse(std::env::args_os().skip(1), &cwd) {
        cli::Command::Run { paths, foreground } => (paths, foreground),
        cli::Command::Help => return instance::print(cli::HELP),
        cli::Command::Version => {
            return instance::print(&format!("rui {}", env!("CARGO_PKG_VERSION")));
        }
        cli::Command::Error(e) => {
            instance::print(&format!("rui: {e}\n\n{}", cli::HELP));
            std::process::exit(2);
        }
    };
    let paths = user_paths();

    // Läuft Rui schon, bekommt es die Pfade, und dieser Prozess ist fertig.
    let request = rui_core::instance::Request {
        paths: open.clone(),
    };
    let mut server = None;
    if instance::enabled() {
        if !foreground && rui_core::instance::forward(&paths.config_dir, &request).unwrap_or(false)
        {
            return;
        }
        if !foreground && instance::detach() {
            return;
        }
        match rui_core::instance::start(&paths.config_dir, &request) {
            rui_core::instance::Start::Forwarded => return,
            rui_core::instance::Start::Primary(s) => server = Some(s),
            rui_core::instance::Start::Alone(e) => eprintln!("rui: single instance off: {e}"),
        }
    }
    let (requests_tx, requests) = async_channel::unbounded();
    if let Some(server) = server {
        let tx = requests_tx.clone();
        server.serve(move |request| {
            let _ = tx.send_blocking(request);
        });
    }
    // Dateien öffnen sich beim Start direkt als Tab, ein Ordner danach als
    // Quick Open (dafür muss das Fenster stehen).
    let (folders, files): (Vec<PathBuf>, Vec<PathBuf>) = open.into_iter().partition(|p| p.is_dir());
    if !folders.is_empty() {
        let _ = requests_tx.try_send(rui_core::instance::Request { paths: folders });
    }

    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    // macOS: Im Finder mit Rui geöffnete Dateien kommen als URL, beim
    // Start wie bei laufendem Rui.
    let tx = requests_tx.clone();
    app.on_open_urls(move |urls| {
        let paths = urls
            .iter()
            .filter_map(|u| cli::path_from_file_url(u))
            .collect();
        let _ = tx.try_send(rui_core::instance::Request { paths });
    });
    app.run(move |cx| {
        gpui_kit::init(cx);
        languages::init();
        settings::init(paths.settings_file(), cx);
        theme::init(paths.themes_dir(), cx);
        bind_keys(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let frame = decoration::resolve(settings::get(cx).decoration);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1000.), px(700.)),
                cx,
            ))),
            window_min_size: Some(size(px(360.), px(240.))),
            ..decoration::window_options(frame)
        };
        let opened = gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| Rui::new(paths, files, window, cx).with_frame(frame))
        });
        #[cfg(feature = "screenshot")]
        if let Some(target) = std::env::var_os("RUI_SCREENSHOT") {
            screenshot::after_open(opened, PathBuf::from(target), cx);
            cx.activate(true);
            return;
        }
        instance::serve(opened, requests, cx);
        cx.activate(true);
    });
}

/// Ablageorte des Benutzers. Bildschirmfotos laufen in einem leeren
/// Ordner, damit sie weder die echte Sitzung zeigen noch überschreiben.
fn user_paths() -> Paths {
    #[cfg(feature = "screenshot")]
    if std::env::var_os("RUI_SCREENSHOT").is_some() && std::env::var_os("RUI_CONFIG_DIR").is_none()
    {
        let dir = std::env::temp_dir().join(format!("rui-shot-{}", std::process::id()));
        return Paths::in_dir(&dir);
    }
    Paths::for_user()
}

#[cfg(test)]
mod tests {
    // Kein `use super::*`: der Glob aus `gpui_kit::*` brächte GPUIs
    // `test`-Makro mit und überdeckte Rusts `#[test]`.
    use super::{Rui, bind_keys, languages, settings, tabs, theme, vim};
    use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext};
    use rui_core::session::{Paths, Session};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    fn setup(cx: &mut TestAppContext) {
        setup_in(&tempfile::tempdir().unwrap().keep(), cx);
    }

    /// Wie `setup`, mit Einstellungen und eigenen Themes unter `dir`.
    fn setup_in(dir: &Path, cx: &mut TestAppContext) {
        let paths = Paths::in_dir(dir);
        cx.update(|cx| {
            gpui_kit::init(cx);
            languages::init();
            settings::init(paths.settings_file(), cx);
            crate::i18n::set(crate::i18n::Lang::De);
            theme::init(paths.themes_dir(), cx);
            bind_keys(cx);
        });
    }

    /// Ein Rui-Fenster mit Konfiguration und Notizen unter `dir`.
    fn window<'a>(
        dir: &Path,
        open: Vec<PathBuf>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Rui>, &'a mut VisualTestContext) {
        let paths = Paths::in_dir(dir);
        let mut rui = None;
        let (_, vcx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| Rui::new(paths, open, window, cx));
            rui = Some(view.clone());
            gpui_kit::base::Root::new(view, window, cx)
        });
        (rui.unwrap(), vcx)
    }

    /// Öffnet `probe.txt` (ausserhalb des Notizen-Ordners) mit `text`.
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
        setup(cx);
        let (rui, vcx) = window(dir.path(), vec![path.clone()], cx);
        (dir, path, rui, vcx)
    }

    fn text(rui: &Entity<Rui>, cx: &mut VisualTestContext) -> String {
        cx.update(|_, cx| rui.read(cx).editor().read(cx).text().to_string())
    }

    fn key(mac: &str) -> String {
        if cfg!(target_os = "macos") {
            mac.to_string()
        } else {
            mac.replace("cmd-", "ctrl-")
        }
    }

    fn has_dialog(cx: &mut VisualTestContext) -> bool {
        use gpui_kit::component::WindowExt as _;
        cx.update(|window, cx| window.has_active_dialog(cx))
    }

    fn click(cx: &mut VisualTestContext, selector: &'static str) {
        cx.run_until_parked();
        let bounds = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} nicht sichtbar"));
        cx.simulate_click(bounds.center(), gpui_kit::Modifiers::default());
        cx.run_until_parked();
    }

    /// Wartezeit für Selbst-Speichern und Sitzung durchlaufen lassen.
    fn settle(cx: &mut VisualTestContext) {
        cx.executor()
            .advance_clock(tabs::SESSION_DELAY + Duration::from_millis(100));
        cx.run_until_parked();
    }

    fn double_click(cx: &mut VisualTestContext, position: gpui_kit::Point<gpui_kit::Pixels>) {
        use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent};
        cx.simulate_click(position, Modifiers::default());
        cx.simulate_event(MouseDownEvent {
            position,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            position,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 2,
        });
        cx.run_until_parked();
    }

    fn tab_count(rui: &Entity<Rui>, cx: &mut VisualTestContext) -> usize {
        cx.update(|_, cx| rui.read(cx).tabs.len())
    }

    #[gpui_kit::test]
    fn vim_spike_bearbeitet_und_speichert(cx: &mut TestAppContext) {
        let (_dir, path, rui, cx) = open("eins\nzwei\ndrei\n", cx);
        cx.update(|_, cx| rui.update(cx, |r, _| r.vim = Some(vim::Vim::default())));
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
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "eis\nXdrei\n");
        // `:q` schliesst den Tab; übrig bleibt ein leerer.
        cx.simulate_keystrokes(": q enter");
        cx.run_until_parked();
        assert_eq!(tab_count(&rui, cx), 1);
        assert!(cx.update(|_, cx| rui.read(cx).tab().path.is_none()));
    }

    #[gpui_kit::test]
    fn speichern_behaelt_encoding_und_zeilenende(cx: &mut TestAppContext) {
        let original: &[u8] = b"Gr\xfcezi\r\nZ\xfcrich\r\n";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("alt.txt");
        std::fs::write(&path, original).unwrap();
        setup(cx);
        let (rui, cx) = window(dir.path(), vec![path.clone()], cx);
        assert_eq!(text(&rui, cx), "Grüezi\nZürich\n");
        cx.simulate_input("Hoi ");
        cx.simulate_keystrokes(&key("cmd-s"));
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
            assert_eq!(
                cx.theme()
                    .highlight_theme
                    .style
                    .syntax
                    .style("keyword")
                    .unwrap()
                    .color,
                Some(gpui_kit::rgb(0xb3a3d1).into())
            );
            // probe.txt → Text, ohne Highlighting.
            assert_eq!(rui.read(cx).tab().language.name, "Text");
        });
    }

    #[gpui_kit::test]
    fn umbruch_umschalten(cx: &mut TestAppContext) {
        let (_dir, _path, rui, cx) = open("eine Zeile\n", cx);
        assert!(cx.update(|_, cx| rui.read(cx).tab().wrap));
        cx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "ctrl-z"
        } else {
            "alt-z"
        });
        assert!(cx.update(|_, cx| !rui.read(cx).tab().wrap));
        assert_eq!(
            text(&rui, cx),
            "eine Zeile\n",
            "Ctrl+Z darf nicht rückgängig machen"
        );
    }

    #[gpui_kit::test]
    fn tab_schliessen_fragt_bei_ungespeicherter_datei(cx: &mut TestAppContext) {
        let (_dir, path, rui, cx) = open("alt\n", cx);
        cx.simulate_input("neu ");
        assert!(cx.update(|_, cx| rui.read(cx).tab().dirty));
        cx.simulate_keystrokes(&key("cmd-w"));
        assert!(has_dialog(cx), "Rückfrage fehlt");
        // Abbrechen: alles bleibt.
        click(cx, "unsaved-cancel");
        assert!(!has_dialog(cx));
        assert_eq!(text(&rui, cx), "neu alt\n");
        // Nicht speichern: Tab weg, ein leerer bleibt, Datei unverändert.
        cx.simulate_keystrokes(&key("cmd-w"));
        click(cx, "unsaved-discard");
        assert_eq!(text(&rui, cx), "");
        cx.update(|_, cx| {
            let r = rui.read(cx);
            assert_eq!(r.tabs.len(), 1);
            assert!(r.tab().path.is_none() && !r.tab().dirty);
        });
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "alt\n");
    }

    #[gpui_kit::test]
    fn speichern_in_der_rueckfrage_speichert_zuerst(cx: &mut TestAppContext) {
        let (_dir, path, rui, cx) = open("alt\n", cx);
        cx.simulate_input("neu ");
        cx.simulate_keystrokes(&key("cmd-w"));
        click(cx, "unsaved-save");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "neu alt\n");
        assert_eq!(text(&rui, cx), "");
    }

    #[gpui_kit::test]
    fn speichern_unter_fragt_nach_pfad_und_erkennt_sprache(cx: &mut TestAppContext) {
        let (dir, _path, rui, cx) = open("", cx);
        cx.simulate_keystrokes(&key("cmd-n"));
        cx.simulate_input("# Titel");
        let target = dir.path().join("neu.md");
        cx.simulate_keystrokes(&key("cmd-shift-s"));
        cx.run_until_parked();
        assert!(cx.did_prompt_for_new_path());
        let t = target.clone();
        cx.simulate_new_path_selection(move |_| Some(t));
        cx.run_until_parked();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "# Titel");
        cx.update(|_, cx| {
            let r = rui.read(cx);
            assert_eq!(r.tab().path.as_deref(), Some(target.as_path()));
            assert_eq!(r.tab().language.name, "Markdown");
            assert!(!r.tab().dirty);
        });
    }

    #[gpui_kit::test]
    fn oeffnen_kommt_in_einen_neuen_tab(cx: &mut TestAppContext) {
        let (dir, path, rui, cx) = open("eins\n", cx);
        let other = dir.path().join("skript.ps1");
        std::fs::write(&other, "Get-Item .\n").unwrap();
        cx.simulate_keystrokes(&key("cmd-shift-o"));
        cx.run_until_parked();
        let o = other.clone();
        cx.simulate_path_prompt_response(move |_| Some(vec![o]));
        cx.run_until_parked();
        assert_eq!(text(&rui, cx), "Get-Item .\n");
        cx.update(|_, cx| {
            let r = rui.read(cx);
            assert_eq!(r.tabs.len(), 2);
            assert_eq!(r.tab().language.name, "PowerShell");
        });
        // Dieselbe Datei nochmals: kein dritter Tab, nur hinspringen.
        cx.update(|window, cx| rui.update(cx, |r, cx| r.open_path(path.clone(), window, cx)));
        assert_eq!(tab_count(&rui, cx), 2);
        assert_eq!(text(&rui, cx), "eins\n");
    }

    #[gpui_kit::test]
    fn tabs_haben_eigenen_text_cursor_und_undo(cx: &mut TestAppContext) {
        let (_dir, _path, rui, cx) = open("", cx);
        cx.simulate_input("erster");
        cx.simulate_keystrokes(&key("cmd-t"));
        cx.simulate_input("zweiter");
        assert_eq!(tab_count(&rui, cx), 2);
        cx.simulate_keystrokes("ctrl-tab");
        assert_eq!(text(&rui, cx), "erster");
        cx.simulate_keystrokes(&key("cmd-z"));
        assert_eq!(text(&rui, cx), "");
        cx.simulate_keystrokes(&key("cmd-2"));
        assert_eq!(
            text(&rui, cx),
            "zweiter",
            "Undo darf den anderen Tab nicht treffen"
        );
        cx.simulate_keystrokes("ctrl-shift-tab");
        assert_eq!(cx.update(|_, cx| rui.read(cx).active), 0);
        cx.simulate_keystrokes(&key("cmd-9"));
        assert_eq!(cx.update(|_, cx| rui.read(cx).active), 1);
    }

    #[gpui_kit::test]
    fn unbenannter_tab_wird_von_selbst_zur_notiz(cx: &mut TestAppContext) {
        let (dir, _path, rui, cx) = open("", cx);
        cx.simulate_keystrokes(&key("cmd-n"));
        cx.simulate_input("Einkaufen: Milch");
        settle(cx);
        let notes = dir.path().join("notes");
        let files: Vec<_> = std::fs::read_dir(&notes)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1, "{files:?}");
        let note = &files[0];
        assert!(note.extension().is_some_and(|e| e == "md"));
        assert_eq!(std::fs::read_to_string(note).unwrap(), "Einkaufen: Milch");
        cx.update(|_, cx| {
            let r = rui.read(cx);
            assert_eq!(r.tab().path.as_deref(), Some(note.as_path()));
            assert!(!r.tab().dirty);
            assert_eq!(r.tab().language.name, "Markdown");
        });
        // Weiterschreiben speichert wieder von selbst.
        cx.simulate_input(", Brot");
        settle(cx);
        assert_eq!(
            std::fs::read_to_string(note).unwrap(),
            "Einkaufen: Milch, Brot"
        );
        // Eine Notiz schliesst ohne Rückfrage.
        cx.simulate_keystrokes(&key("cmd-w"));
        assert!(!has_dialog(cx));
    }

    #[gpui_kit::test]
    fn leere_tabs_hinterlassen_keine_dateien(cx: &mut TestAppContext) {
        let (dir, _path, _rui, cx) = open("", cx);
        cx.simulate_keystrokes(&key("cmd-n"));
        cx.simulate_input("   ");
        settle(cx);
        cx.simulate_keystrokes(&key("cmd-w"));
        settle(cx);
        assert!(
            !dir.path().join("notes").exists()
                || std::fs::read_dir(dir.path().join("notes")).unwrap().count() == 0
        );
    }

    #[gpui_kit::test]
    fn sitzung_kommt_mit_ungespeichertem_wieder(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.ps1");
        let b = dir.path().join("b.txt");
        std::fs::write(&a, "Get-Item .\n").unwrap();
        std::fs::write(&b, "bleibt\n").unwrap();
        setup(cx);
        {
            let (rui, vcx) = window(dir.path(), vec![a.clone(), b.clone()], cx);
            vcx.simulate_keystrokes(&key("cmd-1"));
            vcx.simulate_input("# neu\n");
            vcx.simulate_keystrokes(&key("cmd-n"));
            vcx.simulate_input("Notiz");
            vcx.simulate_keystrokes(&key("cmd-1"));
            // Beenden: keine Rückfrage, die Sitzung hält alles.
            let closed =
                vcx.update(|window, cx| rui.update(cx, |r, cx| r.should_close(window, cx)));
            assert!(closed);
            assert!(!has_dialog(vcx));
        }
        // Die Datei selbst ist unverändert – nicht automatisch gespeichert.
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "Get-Item .\n");
        let session = Session::load(&Paths::in_dir(dir.path()).session_file());
        assert_eq!(session.tabs.len(), 3);
        assert_eq!(session.active, 0);

        let (rui, vcx) = window(dir.path(), vec![], cx);
        vcx.update(|_, cx| {
            let r = rui.read(cx);
            assert_eq!(r.tabs.len(), 3);
            assert_eq!(r.active, 0);
            assert!(r.tab().dirty);
            assert_eq!(r.tab().language.name, "PowerShell");
            assert_eq!(
                r.editor().read(cx).text().to_string(),
                "# neu\nGet-Item .\n"
            );
            // Cursor steht, wo er war.
            assert_eq!(r.editor().read(cx).cursor_position().line, 1);
            assert!(!r.tabs[1].dirty);
            // Die namenlose Notiz liegt inzwischen im Notizen-Ordner.
            assert!(
                r.tabs[2]
                    .path
                    .as_ref()
                    .unwrap()
                    .starts_with(dir.path().join("notes"))
            );
            assert_eq!(r.tabs[2].editor.read(cx).text().to_string(), "Notiz");
        });
        // Speichern schreibt den wiederhergestellten Stand.
        vcx.simulate_keystrokes(&key("cmd-s"));
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "# neu\nGet-Item .\n");
    }

    #[gpui_kit::test]
    fn sitzung_ueberschreibt_keine_fremde_aenderung(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.txt");
        std::fs::write(&a, "basis\n").unwrap();
        setup(cx);
        {
            let (rui, vcx) = window(dir.path(), vec![a.clone()], cx);
            vcx.simulate_input("mein ");
            vcx.update(|window, cx| rui.update(cx, |r, cx| r.should_close(window, cx)));
        }
        std::fs::write(&a, "fremd und anders\n").unwrap();
        let (rui, vcx) = window(dir.path(), vec![], cx);
        assert_eq!(text(&rui, vcx), "mein basis\n");
        assert!(vcx.update(|_, cx| rui.read(cx).message.contains("Von aussen geändert")));
        vcx.simulate_keystrokes(&key("cmd-s"));
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "fremd und anders\n");
        assert!(vcx.update(|_, cx| rui.read(cx).message.contains("von aussen")));
    }

    #[gpui_kit::test]
    fn umbenennen_im_tab(cx: &mut TestAppContext) {
        let (dir, path, rui, cx) = open("Write-Host 1\n", cx);
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        assert!(cx.debug_bounds("tab-rename").is_some(), "Feld fehlt");
        // Markiert ist der Name ohne Endung: Tippen ersetzt nur ihn.
        cx.simulate_input("skript");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(dir.path().join("skript.txt").exists());
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        cx.simulate_keystrokes(&key("cmd-a"));
        cx.simulate_input("skript.ps1");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let target = dir.path().join("skript.ps1");
        assert!(!path.exists());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "Write-Host 1\n");
        cx.update(|_, cx| {
            let r = rui.read(cx);
            assert!(r.renaming.is_none());
            assert_eq!(r.tab().path.as_deref(), Some(target.as_path()));
            assert_eq!(r.tab().language.name, "PowerShell");
        });
        // Ein belegter Name: nichts passiert, das Feld bleibt offen.
        std::fs::write(dir.path().join("da.txt"), "fremd").unwrap();
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        cx.simulate_keystrokes(&key("cmd-a"));
        cx.simulate_input("da.txt");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(
            std::fs::read_to_string(dir.path().join("da.txt")).unwrap(),
            "fremd"
        );
        assert!(cx.update(|_, cx| rui.read(cx).renaming.is_some()));
    }

    #[gpui_kit::test]
    fn doppelklick_auf_tab_benennt_um_und_auf_leere_flaeche_gibt_neuen_tab(
        cx: &mut TestAppContext,
    ) {
        let (_dir, _path, rui, cx) = open("x", cx);
        cx.simulate_keystrokes(&key("cmd-n"));
        cx.run_until_parked();
        assert_eq!(tab_count(&rui, cx), 2);
        let space = cx.debug_bounds("tab-space").expect("Tab-Leiste fehlt");
        double_click(cx, space.center());
        assert_eq!(tab_count(&rui, cx), 3);
        // Einfacher Klick wechselt nur.
        let first = cx.debug_bounds("tab-0").unwrap();
        cx.simulate_click(first.center(), gpui_kit::Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(rui.read(cx).active, 0);
            assert!(rui.read(cx).renaming.is_none());
        });
        double_click(cx, first.center());
        cx.update(|_, cx| {
            let r = rui.read(cx);
            assert_eq!(r.active, 0);
            assert!(r.renaming.is_some());
        });
    }

    #[gpui_kit::test]
    fn klick_auf_dateinamen_unten_kopiert_den_pfad(cx: &mut TestAppContext) {
        let (_dir, path, rui, cx) = open("x", cx);
        let file = cx.debug_bounds("status-file").expect("Dateiname fehlt");
        cx.simulate_click(file.center(), gpui_kit::Modifiers::default());
        cx.run_until_parked();
        let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
        assert_eq!(copied.as_deref(), Some(path.to_string_lossy().as_ref()));
        let message = cx.update(|_, cx| rui.read(cx).message.to_string());
        assert!(message.contains(&*path.to_string_lossy()), "{message}");

        // Unbenannter Tab: nichts kopieren, nur Hinweis.
        cx.simulate_keystrokes(&key("cmd-n"));
        cx.run_until_parked();
        let file = cx.debug_bounds("status-file").unwrap();
        cx.simulate_click(file.center(), gpui_kit::Modifiers::default());
        cx.run_until_parked();
        let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
        assert_eq!(copied.as_deref(), Some(path.to_string_lossy().as_ref()));
    }

    #[gpui_kit::test]
    fn rechtsklick_auf_tab_zeigt_menue_mit_pfad_kopieren(cx: &mut TestAppContext) {
        use gpui_kit::{Modifiers, MouseButton};
        let (_dir, path, rui, cx) = open("x", cx);
        cx.simulate_keystrokes(&key("cmd-n"));
        cx.run_until_parked();
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("vorher".into()));
        // Rechtsklick auf den ersten (gespeicherten) Tab, erster Eintrag.
        let first = cx.debug_bounds("tab-0").unwrap().center();
        cx.simulate_mouse_down(first, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(first, MouseButton::Right, Modifiers::default());
        cx.run_until_parked();
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();
        let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
        assert_eq!(copied.as_deref(), Some(path.to_string_lossy().as_ref()));
        // Der aktive Tab bleibt der neue: Das Menü wirkt auf den geklickten.
        cx.update(|_, cx| assert_eq!(rui.read(cx).active, 1));
    }

    #[gpui_kit::test]
    fn weiterer_start_oeffnet_tab_und_ordner_im_laufenden_fenster(cx: &mut TestAppContext) {
        use rui_core::instance::Request;
        let dir = tempfile::tempdir().unwrap();
        let projekt = dir.path().join("projekt");
        std::fs::create_dir_all(&projekt).unwrap();
        std::fs::write(projekt.join("deploy.ps1"), "Get-Item\n").unwrap();
        let a = dir.path().join("a.txt");
        std::fs::write(&a, "A\n").unwrap();
        setup(cx);
        let (rui, cx) = window(dir.path(), vec![a.clone()], cx);

        // `rui a.txt` bei offenem a.txt: kein zweiter Tab.
        let request = |paths: Vec<PathBuf>| Request { paths };
        cx.update(|window, cx| {
            rui.update(cx, |this, cx| {
                this.open_request(request(vec![a.clone()]), window, cx)
            })
        });
        assert_eq!(tab_count(&rui, cx), 1);

        // `rui projekt`: Quick Open nur über diesen Ordner.
        cx.update(|window, cx| {
            rui.update(cx, |this, cx| {
                this.open_request(request(vec![projekt.clone()]), window, cx)
            })
        });
        cx.run_until_parked();
        assert!(has_dialog(cx));
        cx.simulate_input("depl");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(text(&rui, cx), "Get-Item\n");
        assert_eq!(tab_count(&rui, cx), 2);
        assert_eq!(cx.update(|_, cx| rui.read(cx).folder.clone()), Some(projekt));
    }

    #[gpui_kit::test]
    fn quick_open_findet_und_oeffnet(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let notes = dir.path().join("notes");
        std::fs::create_dir_all(notes.join("careum")).unwrap();
        std::fs::write(notes.join("careum/Deploy-Paket.ps1"), "Start-ADTProcess\n").unwrap();
        std::fs::write(notes.join("Einkauf.md"), "Milch\n").unwrap();
        setup(cx);
        let (rui, cx) = window(dir.path(), vec![], cx);
        cx.simulate_keystrokes(&key("cmd-o"));
        cx.run_until_parked();
        assert!(has_dialog(cx));
        cx.simulate_input("dpl");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!has_dialog(cx));
        assert_eq!(text(&rui, cx), "Start-ADTProcess\n");
        assert_eq!(tab_count(&rui, cx), 1, "der leere Tab wird ersetzt");
    }

    #[gpui_kit::test]
    fn suche_cmd_k_fuehrt_befehle_aus(cx: &mut TestAppContext) {
        let (_dir, _path, rui, cx) = open("x\n", cx);
        cx.simulate_keystrokes(&key("cmd-k"));
        cx.run_until_parked();
        assert!(has_dialog(cx));
        cx.simulate_input("umbruch");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!has_dialog(cx));
        assert!(cx.update(|_, cx| !rui.read(cx).tab().wrap));
        // Englische Begriffe finden dieselben Befehle.
        cx.simulate_keystrokes(&key("cmd-k"));
        cx.run_until_parked();
        cx.simulate_input("new tab");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(tab_count(&rui, cx), 2);
        // Danach tippt man wieder im Editor.
        cx.simulate_input("weiter");
        assert_eq!(text(&rui, cx), "weiter");
    }

    #[gpui_kit::test]
    fn gehe_zu_zeile(cx: &mut TestAppContext) {
        let (_dir, _path, rui, cx) = open("eins\nzwei\ndrei\nvier\n", cx);
        cx.simulate_keystrokes(&key("cmd-g"));
        cx.run_until_parked();
        assert!(has_dialog(cx));
        cx.simulate_input("3:2");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!has_dialog(cx));
        let pos = cx.update(|_, cx| rui.read(cx).editor().read(cx).cursor_position());
        assert_eq!((pos.line, pos.character), (2, 1));
        assert_eq!(text(&rui, cx), "eins\nzwei\ndrei\nvier\n");
    }

    #[gpui_kit::test]
    fn beenden_sichert_die_sitzung_statt_zu_fragen(cx: &mut TestAppContext) {
        let (dir, _path, rui, cx) = open("x", cx);
        cx.simulate_input("y");
        let closed = cx.update(|window, cx| rui.update(cx, |r, cx| r.should_close(window, cx)));
        assert!(closed);
        assert!(!has_dialog(cx));
        let session = Session::load(&Paths::in_dir(dir.path()).session_file());
        assert_eq!(session.tabs[0].unsaved.as_deref(), Some("yx"));
    }

    #[gpui_kit::test]
    fn beenden_fragt_wenn_die_sitzung_nicht_geschrieben_werden_kann(cx: &mut TestAppContext) {
        let (dir, _path, rui, cx) = open("x", cx);
        // Wo der Konfigurationsordner hin soll, liegt eine Datei.
        std::fs::write(dir.path().join("config"), "kein Ordner").unwrap();
        cx.simulate_input("y");
        let closed = cx.update(|window, cx| rui.update(cx, |r, cx| r.should_close(window, cx)));
        assert!(!closed);
        assert!(has_dialog(cx));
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

    /// Jeder Befehl der `Cmd/Ctrl+K`-Suche hat ein gültiges Kürzel, und
    /// kein Kürzel ist doppelt vergeben.
    #[test]
    fn befehlstabelle_ist_eindeutig() {
        use super::commands::COMMANDS;
        let mut seen = std::collections::HashSet::new();
        for command in COMMANDS {
            for key in command.mac.iter().chain(command.other) {
                assert!(
                    gpui_kit::Keystroke::parse(key).is_ok(),
                    "{key} in {}",
                    command.label.de
                );
            }
            for key in command.keys() {
                assert!(seen.insert(*key), "{key} doppelt ({})", command.label.de);
            }
        }
    }

    fn theme_name(cx: &mut VisualTestContext) -> String {
        use gpui_kit::component::ActiveTheme as _;
        cx.update(|_, cx| cx.theme().theme_name().to_string())
    }

    /// Ein Fenster, dessen Einstellungen und Themes unter `dir` liegen.
    fn window_in<'a>(
        dir: &Path,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Rui>, &'a mut VisualTestContext) {
        setup_in(dir, cx);
        window(dir, vec![], cx)
    }

    #[gpui_kit::test]
    fn theme_aus_den_einstellungen_und_hell_dunkel_erzwingen(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        std::fs::write(
            dir.path().join("config/settings.toml"),
            "theme = \"Nord\"\nappearance = \"light\"\n",
        )
        .unwrap();
        let (_rui, cx) = window_in(dir.path(), cx);
        // Nord hat nur eine dunkle Ausprägung: Auch „hell“ zeigt sie.
        assert_eq!(theme_name(cx), "Nord Dark");
        cx.update(|_, cx| {
            settings::update(cx, |s| s.theme = "Gruvbox".into()).unwrap();
        });
        cx.run_until_parked();
        assert_eq!(theme_name(cx), "Gruvbox Light");
        cx.update(|_, cx| {
            settings::update(cx, |s| {
                s.appearance = rui_core::settings::AppearanceSetting::Dark
            })
            .unwrap();
        });
        cx.run_until_parked();
        assert_eq!(theme_name(cx), "Gruvbox Dark");
        let saved = std::fs::read_to_string(dir.path().join("config/settings.toml")).unwrap();
        assert!(saved.contains("theme = \"Gruvbox\""), "{saved}");
        assert!(saved.contains("appearance = \"dark\""), "{saved}");
    }

    #[gpui_kit::test]
    fn theme_auswahl_zeigt_vorschau_und_escape_stellt_zurueck(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (_rui, cx) = window_in(dir.path(), cx);
        cx.update(|_, cx| {
            settings::update(cx, |s| {
                s.appearance = rui_core::settings::AppearanceSetting::Dark
            })
            .unwrap();
        });
        cx.run_until_parked();
        assert_eq!(theme_name(cx), "Sage Dark");
        cx.dispatch_action(super::SelectTheme);
        cx.run_until_parked();
        assert!(has_dialog(cx));
        // Pfeil runter: das nächste Theme ist sofort zu sehen.
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        assert_eq!(theme_name(cx), "Catppuccin Dark");
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        assert_eq!(theme_name(cx), "Dracula Dark");
        // Escape: zurück, nichts gespeichert.
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!has_dialog(cx));
        assert_eq!(theme_name(cx), "Sage Dark");
        assert_eq!(cx.update(|_, cx| settings::get(cx).theme.clone()), "Sage");

        // Suchen und Enter: übernommen und gespeichert.
        cx.dispatch_action(super::SelectTheme);
        cx.run_until_parked();
        cx.simulate_input("tokyo");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!has_dialog(cx));
        assert_eq!(theme_name(cx), "Tokyo Night Dark");
        assert_eq!(
            cx.update(|_, cx| settings::get(cx).theme.clone()),
            "Tokyo Night"
        );
        let saved = std::fs::read_to_string(dir.path().join("config/settings.toml")).unwrap();
        assert!(saved.contains("theme = \"Tokyo Night\""), "{saved}");
    }

    #[gpui_kit::test]
    fn eigenes_theme_aus_dem_konfigurationsordner(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let themes = dir.path().join("config/themes");
        std::fs::create_dir_all(&themes).unwrap();
        let sage = rui_core::theme::BUILTIN[0];
        let mine = sage
            .replace("name = \"Sage\"", "name = \"Mein Theme\"")
            .replace("bg = \"#1b211c\"", "bg = \"#101010\"");
        std::fs::write(themes.join("mein.toml"), &mine).unwrap();
        std::fs::write(
            dir.path().join("config/settings.toml"),
            "theme = \"Mein Theme\"\nappearance = \"dark\"\n",
        )
        .unwrap();
        let (_rui, cx) = window_in(dir.path(), cx);
        use gpui_kit::component::ActiveTheme as _;
        assert_eq!(theme_name(cx), "Mein Theme Dark");
        assert_eq!(
            cx.update(|_, cx| cx.theme().background),
            gpui_kit::rgb(0x101010).into()
        );
        // Datei geändert: nach dem Neuladen gilt die neue Farbe.
        std::fs::write(
            themes.join("mein.toml"),
            mine.replace("bg = \"#101010\"", "bg = \"#202020\""),
        )
        .unwrap();
        cx.update(|_, cx| theme::reload(cx));
        assert_eq!(
            cx.update(|_, cx| cx.theme().background),
            gpui_kit::rgb(0x202020).into()
        );
        // Datei weg: zurück auf Sage, ohne Absturz.
        std::fs::remove_file(themes.join("mein.toml")).unwrap();
        cx.update(|_, cx| theme::reload(cx));
        assert_eq!(theme_name(cx), "Sage Dark");
    }

    #[gpui_kit::test]
    fn einstellungen_gelten_sofort_fuer_alle_tabs(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (rui, cx) = window_in(dir.path(), cx);
        cx.simulate_keystrokes(&key("cmd-t"));
        assert_eq!(tab_count(&rui, cx), 2);
        assert!(cx.update(|_, cx| rui.read(cx).tabs.iter().all(|t| t.wrap)));
        cx.update(|_, cx| settings::update(cx, |s| s.word_wrap = false).unwrap());
        cx.run_until_parked();
        assert!(cx.update(|_, cx| rui.read(cx).tabs.iter().all(|t| !t.wrap)));
        // Umbruch per Kürzel landet in den Einstellungen.
        cx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "ctrl-z"
        } else {
            "alt-z"
        });
        cx.run_until_parked();
        assert!(cx.update(|_, cx| settings::get(cx).word_wrap));
        assert!(cx.update(|_, cx| rui.read(cx).tabs.iter().all(|t| t.wrap)));
        // Tabbreite 2 mit Leerzeichen: Tab fügt zwei Leerzeichen ein.
        cx.update(|_, cx| settings::update(cx, |s| s.tab_size = 2).unwrap());
        cx.run_until_parked();
        cx.simulate_keystrokes("tab");
        assert_eq!(text(&rui, cx), "  ");
    }

    #[gpui_kit::test]
    fn notizen_ordner_und_endung_aus_den_einstellungen(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (rui, cx) = window_in(dir.path(), cx);
        let other = dir.path().join("anderswo");
        let o = other.clone();
        cx.update(|_, cx| {
            settings::update(cx, |s| {
                s.notes_folder = Some(o);
                s.note_extension = rui_core::settings::NoteExtension::Txt;
            })
            .unwrap()
        });
        cx.run_until_parked();
        cx.simulate_input("Notiz");
        settle(cx);
        let files: Vec<_> = std::fs::read_dir(&other)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1, "{files:?}");
        assert!(files[0].extension().is_some_and(|e| e == "txt"));
        assert!(cx.update(|_, cx| rui.read(cx).paths.notes_dir == other));
    }

    #[gpui_kit::test]
    fn einstellungen_oeffnen_mit_kuerzel(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (_rui, cx) = window_in(dir.path(), cx);
        cx.simulate_keystrokes(&key("cmd-i"));
        cx.run_until_parked();
        assert!(has_dialog(cx));
        assert!(cx.debug_bounds("settings").is_some());
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!has_dialog(cx));
        // Mac: auch Cmd+, wie überall auf dem Mac.
        if cfg!(target_os = "macos") {
            cx.simulate_keystrokes("cmd-,");
            cx.run_until_parked();
            assert!(has_dialog(cx));
        }
    }

    #[gpui_kit::test]
    fn sprache_umschalten(cx: &mut TestAppContext) {
        use super::i18n::{Lang, get};
        let dir = tempfile::tempdir().unwrap();
        let (rui, cx) = window_in(dir.path(), cx);
        cx.update(|_, cx| {
            settings::update(cx, |s| s.language = rui_core::settings::UiLanguage::En).unwrap()
        });
        assert_eq!(get(), Lang::En);
        let label = super::commands::COMMANDS[0].label.get();
        assert_eq!(label, "New tab");
        cx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "ctrl-z"
        } else {
            "alt-z"
        });
        assert_eq!(
            cx.update(|_, cx| rui.read(cx).message.to_string()),
            "Word wrap off"
        );
        cx.update(|_, cx| {
            settings::update(cx, |s| s.language = rui_core::settings::UiLanguage::De).unwrap()
        });
        assert_eq!(super::commands::COMMANDS[0].label.get(), "Neuer Tab");
        let saved = std::fs::read_to_string(dir.path().join("config/settings.toml")).unwrap();
        assert!(saved.contains("language = \"de\""), "{saved}");
    }

    #[gpui_kit::test]
    fn statusleiste_hat_knoepfe_fuer_suche_theme_und_einstellungen(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (_rui, cx) = window_in(dir.path(), cx);
        for (button, dialog) in [
            ("status-search", "search"),
            ("status-theme", "theme-picker"),
            ("status-settings", "settings"),
        ] {
            click(cx, button);
            assert!(
                cx.debug_bounds(dialog).is_some(),
                "{button} öffnet {dialog} nicht"
            );
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
            assert!(!has_dialog(cx), "{dialog} bleibt offen");
        }
    }

    #[gpui_kit::test]
    fn kaputte_einstellungen_melden_sich(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        std::fs::write(
            dir.path().join("config/settings.toml"),
            "font_size = \"riesig\"",
        )
        .unwrap();
        let (rui, cx) = window_in(dir.path(), cx);
        let message = cx.update(|_, cx| rui.read(cx).message.to_string());
        assert!(
            message.starts_with("Einstellungen nicht gelesen"),
            "{message}"
        );
        // Die Datei bleibt, bis jemand etwas ändert.
        assert_eq!(
            std::fs::read_to_string(dir.path().join("config/settings.toml")).unwrap(),
            "font_size = \"riesig\""
        );
    }
}
