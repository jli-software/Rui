//! Start von der Kommandozeile und Einzelinstanz (siehe
//! `rui_core::instance`): weitere Starts landen als Tab im laufenden Fenster.

use std::path::PathBuf;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use rui_core::instance::Request;

use crate::view::Rui;

/// Einzelinstanz aus bei Messungen und Bildschirmfotos (die sollen nie im
/// echten Fenster landen) und mit `RUI_SINGLE_INSTANCE=0`.
pub fn enabled() -> bool {
    std::env::var_os("RUI_MEASURE").is_none()
        && std::env::var_os("RUI_SCREENSHOT").is_none()
        && std::env::var("RUI_SINGLE_INSTANCE").as_deref() != Ok("0")
}

/// Aus dem Terminal gestartet, soll `rui datei` die Shell gleich
/// zurückgeben. Dazu startet Rui sich selbst losgelöst neu und beendet sich.
/// Windows braucht das nicht: Die Release-Binary ist ein GUI-Programm, auf
/// das die Konsole ohnehin nicht wartet.
#[cfg(unix)]
pub fn detach() -> bool {
    use std::io::IsTerminal as _;
    use std::os::unix::process::CommandExt as _;

    if std::env::var_os("RUI_DETACHED").is_some() || !std::io::stderr().is_terminal() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let mut command = std::process::Command::new(exe);
    command
        .args(std::env::args_os().skip(1))
        .env("RUI_DETACHED", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    // Eigene Sitzung: Schliesst man das Terminal, bleibt Rui offen.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    command.spawn().is_ok()
}

#[cfg(not(unix))]
pub fn detach() -> bool {
    false
}

/// Text für `--help`/`--version` ausgeben. Unter Windows hat die
/// Release-Binary keine Konsole; sie hängt sich dafür an die des Aufrufers.
pub fn print(text: &str) {
    // Nur ohne Ausgabe-Handle: Ist die Ausgabe umgeleitet (`> datei`,
    // Pipe), gilt die Umleitung.
    #[cfg(all(windows, not(debug_assertions)))]
    unsafe {
        use windows_sys::Win32::System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
        };
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        if handle.is_null() || handle as isize == -1 {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    use std::io::Write as _;
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{text}");
    let _ = out.flush();
}

/// Nimmt Anfragen weiterer Starts (und auf dem Mac Dateien aus dem Finder)
/// entgegen, sobald das Fenster offen ist.
pub fn serve(
    opened: Task<anyhow::Result<(AnyWindowHandle, Entity<Rui>)>>,
    requests: async_channel::Receiver<Request>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        let Ok((window, rui)) = opened.await else {
            return;
        };
        while let Ok(request) = requests.recv().await {
            let _ = cx.update_window(window, |_, window, cx| {
                rui.update(cx, |this, cx| this.open_request(request, window, cx));
                window.activate_window();
            });
            cx.update(|cx| cx.activate(true));
        }
    })
    .detach();
}

impl Rui {
    /// Dateien öffnen sich als Tab (eine offene springt nach vorne), ein
    /// Ordner öffnet Quick Open darin.
    pub(crate) fn open_request(
        &mut self,
        request: Request,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut folder: Option<PathBuf> = None;
        for path in request.paths {
            if path.is_dir() {
                folder = Some(path);
            } else {
                self.open_path(path, window, cx);
            }
        }
        if let Some(folder) = folder {
            // Ein offener Dialog weicht; auch eine Rückfrage, deren
            // „Abbrechen“ nichts verliert.
            if window.has_active_dialog(cx) {
                window.close_dialog(cx);
            }
            self.quick_open(Some(folder), window, cx);
        }
        cx.notify();
    }
}

// ------------------------------------------- Terminal-Befehl, Standard-App

use rui_core::integration::{self, CliStatus};

use crate::i18n::t;
use crate::{DefaultApp, InstallCli, UninstallCli};

/// Meldung zum Stand des Terminal-Befehls.
fn cli_message(status: &CliStatus) -> String {
    let location = status.location.display();
    if !status.installed {
        return match &status.other {
            Some(other) => format!(
                "{} {}",
                t("`rui` starts another copy:", "`rui` startet eine andere Kopie:"),
                other.display()
            ),
            None => t("Terminal command `rui` removed", "Terminal-Befehl `rui` entfernt").into(),
        };
    }
    let mut text = format!(
        "{} ({location})",
        t("Terminal command `rui` ready", "Terminal-Befehl `rui` eingerichtet")
    );
    if cfg!(windows) {
        text.push_str(t(
            " – applies to newly opened terminals",
            " – gilt in neu geöffneten Terminals",
        ));
    } else if !status.in_path {
        text.push_str(t(
            " – add ~/.local/bin to PATH",
            " – ~/.local/bin noch in den PATH aufnehmen",
        ));
    }
    text
}

impl Rui {
    pub(crate) fn on_install_cli(&mut self, _: &InstallCli, _: &mut Window, cx: &mut Context<Self>) {
        self.message = match integration::install_cli() {
            Ok(status) => cli_message(&status),
            Err(e) => format!("{}: {e}", t("Not installed", "Nicht eingerichtet")),
        }
        .into();
        cx.notify();
    }

    pub(crate) fn on_uninstall_cli(
        &mut self,
        _: &UninstallCli,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.message = match integration::uninstall_cli() {
            Ok(status) => cli_message(&status),
            Err(e) => format!("{}: {e}", t("Not removed", "Nicht entfernt")),
        }
        .into();
        cx.notify();
    }

    /// Kein System lässt ein Programm sich selbst zum Standard machen. Rui
    /// meldet sich an (Linux) bzw. zeigt den Weg dorthin.
    pub(crate) fn on_default_app(&mut self, _: &DefaultApp, _: &mut Window, cx: &mut Context<Self>) {
        self.message = default_app().into();
        cx.notify();
    }

    /// macOS: Beim allerersten Start aus dem Programme-Ordner den Befehl
    /// `rui` anlegen (siehe `integration::auto_install_cli`).
    #[cfg(target_os = "macos")]
    pub(crate) fn auto_install_cli(&mut self, first_start: bool) {
        if let Some(link) = integration::auto_install_cli(first_start) {
            self.message = format!(
                "{} ({})",
                t("Terminal command `rui` ready", "Terminal-Befehl `rui` eingerichtet"),
                link.display()
            )
            .into();
        }
    }
}

#[cfg(target_os = "macos")]
fn default_app() -> String {
    t(
        "Finder: select a file → Get Info (⌘I) → Open with: Rui → Change All",
        "Finder: Datei wählen → Informationen (⌘I) → Öffnen mit: Rui → Alle ändern",
    )
    .into()
}

#[cfg(windows)]
fn default_app() -> String {
    match integration::open_default_apps() {
        Ok(()) => t(
            "Default apps: search for Rui, or right-click a file → Open with → Rui → Always",
            "Standard-Apps: nach Rui suchen, oder Rechtsklick auf eine Datei → Öffnen mit → Rui → Immer",
        )
        .into(),
        Err(e) => e,
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn default_app() -> String {
    match integration::register_desktop() {
        Ok(_) => t(
            "Rui is under “Open with”. Default for .txt: xdg-mime default rui.desktop text/plain",
            "Rui steht unter „Öffnen mit“. Standard für .txt: xdg-mime default rui.desktop text/plain",
        )
        .into(),
        Err(e) => e,
    }
}
