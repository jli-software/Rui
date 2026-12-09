//! Kommandozeile: `rui datei.txt`, `rui .`, `rui --version`.
//!
//! Hier steht nur das Zerlegen der Argumente, damit es sich ohne Fenster
//! testen lässt. Was mit den Pfaden passiert, entscheidet die App.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Was der Aufruf will.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Rui starten (oder das laufende nach vorne holen) und `paths` öffnen.
    Run {
        /// Absolut, aber nicht aufgelöst: Ein Symlink bleibt unter seinem
        /// Namen offen, wie man ihn getippt hat. Darf fehlen (`rui neu.md`).
        paths: Vec<PathBuf>,
        /// `--foreground`: im Terminal bleiben statt sich zu lösen.
        foreground: bool,
    },
    Help,
    Version,
    /// Unbekannte Option.
    Error(String),
}

/// Zerlegt die Argumente **ohne** den Programmnamen. Relative Pfade gelten
/// zu `cwd`, dem Arbeitsordner des Aufrufs.
pub fn parse(args: impl IntoIterator<Item = OsString>, cwd: &Path) -> Command {
    let mut paths = Vec::new();
    let mut foreground = false;
    let mut only_paths = false;
    for arg in args {
        let text = arg.to_string_lossy();
        if !only_paths && text.starts_with('-') && text.len() > 1 {
            match text.as_ref() {
                "--" => only_paths = true,
                "-h" | "--help" => return Command::Help,
                "-V" | "--version" => return Command::Version,
                "-f" | "--foreground" => foreground = true,
                // Ältere macOS-Versionen hängen beim Start aus dem Finder
                // eine Prozessnummer an.
                s if s.starts_with("-psn_") => {}
                s => return Command::Error(format!("unknown option: {s}")),
            }
            continue;
        }
        let path = PathBuf::from(arg);
        let joined = if path.is_absolute() {
            path
        } else {
            cwd.join(path)
        };
        paths.push(std::path::absolute(&joined).unwrap_or(joined));
    }
    Command::Run { paths, foreground }
}

/// Hilfe für `rui --help`, englisch wie die Kommandozeile überall.
pub const HELP: &str = "\
Rui – a fast, simple text editor

Usage:
  rui                 open Rui (or bring the running one to the front)
  rui FILE...         open files as tabs; a missing file is created on save
  rui FOLDER          search the folder's files (Quick Open)

Options:
  -f, --foreground    stay attached to the terminal
  -V, --version       print the version
  -h, --help          print this help

If Rui is already running, files open as tabs in its window.";

/// `file:///Users/a/Notiz%20neu.md` → `/Users/a/Notiz neu.md`. So meldet
/// macOS Dateien, die im Finder mit Rui geöffnet werden. Anderes als
/// `file:` liefert `None`.
pub fn path_from_file_url(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    // `file://localhost/…` ist dasselbe wie `file:///…`.
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = percent_decode(rest.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Some(PathBuf::from(OsString::from_vec(bytes)))
    }
    #[cfg(not(unix))]
    {
        // Windows bekommt Dateien über die Kommandozeile, nicht als URL.
        let text = String::from_utf8(bytes).ok()?;
        Some(PathBuf::from(text.trim_start_matches('/')))
    }
}

fn percent_decode(input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' {
            let hex = input.get(i + 1..i + 3)?;
            let text = std::str::from_utf8(hex).ok()?;
            out.push(u8::from_str_radix(text, 16).ok()?);
            i += 3;
        } else {
            out.push(input[i]);
            i += 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Command {
        parse(
            args.iter().map(OsString::from),
            Path::new(if cfg!(windows) { r"C:\work" } else { "/work" }),
        )
    }

    fn paths(command: Command) -> Vec<PathBuf> {
        match command {
            Command::Run { paths, .. } => paths,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn relative_pfade_gelten_zum_aufrufer() {
        let cwd = PathBuf::from(if cfg!(windows) { r"C:\work" } else { "/work" });
        assert_eq!(
            paths(run(&["notiz.md", "./sub/x.ps1"])),
            vec![cwd.join("notiz.md"), cwd.join("sub").join("x.ps1")]
        );
        // `rui .` ist der Arbeitsordner selbst.
        assert_eq!(paths(run(&["."])), vec![cwd.clone()]);
    }

    #[test]
    fn optionen() {
        assert_eq!(run(&["--version"]), Command::Version);
        assert_eq!(run(&["-h"]), Command::Help);
        assert_eq!(
            run(&["-f", "a.txt"]),
            Command::Run {
                paths: paths(run(&["a.txt"])),
                foreground: true
            }
        );
        assert!(matches!(run(&["--wat"]), Command::Error(_)));
        // Nach `--` ist alles ein Pfad, auch mit Strich vorne.
        assert_eq!(paths(run(&["--", "-notiz.md"])).len(), 1);
        // Der Finder-Anhang älterer macOS-Versionen stört nicht.
        assert!(paths(run(&["-psn_0_12345"])).is_empty());
        // Ein einzelner Strich ist ein Dateiname, keine Option.
        assert_eq!(paths(run(&["-"])).len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn datei_urls_vom_finder() {
        assert_eq!(
            path_from_file_url("file:///Users/a/Notiz%20neu%C3%A4.md"),
            Some(PathBuf::from("/Users/a/Notiz neuä.md"))
        );
        assert_eq!(
            path_from_file_url("file://localhost/tmp/x"),
            Some(PathBuf::from("/tmp/x"))
        );
        assert_eq!(path_from_file_url("https://example.com/x"), None);
        assert_eq!(path_from_file_url("file:///kaputt%2"), None);
    }
}
