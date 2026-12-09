//! Sitzung und Ablageorte: Was beim nächsten Start wieder offen ist.
//!
//! Grundsatz „nichts geht verloren“: Die Sitzung hält für jeden Tab den
//! Pfad und – solange er ungespeicherte Änderungen hat – den ganzen Text.
//! Beim Start gewinnt dieser Text gegen die Datei auf der Platte.
//!
//! Die Datei ist JSON (`session.json` im Konfigurationsordner): Sie hält
//! beliebig lange Texte mit allen Sonderzeichen, und jedes Feld ist
//! `#[serde(default)]`, damit eine ältere Sitzung immer noch lädt.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::document::{FileVersion, LineEnding, SavePrecondition, write_atomic};

/// Ein Tab zwischen zwei Programmstarts.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabSession {
    /// `None` bei einem namenlosen Tab.
    pub path: Option<PathBuf>,
    /// Nur gesetzt, wenn der Tab ungespeicherte Änderungen hatte.
    pub unsaved: Option<String>,
    /// Cursor als Byte-Offset im Text.
    pub cursor: usize,
    pub encoding: Option<String>,
    pub bom: bool,
    pub line_ending: Option<LineEnding>,
    /// Revision, auf der `unsaved` beruht. So erkennt Rui beim Start, dass
    /// die Datei inzwischen von aussen geändert wurde.
    pub base_version: Option<FileVersion>,
    /// Entstehungszeit (ms seit Epoche): Eine namenlose Notiz von gestern
    /// bekommt nach dem Neustart nicht das heutige Datum in den Namen.
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<TabSession>,
    /// Index des aktiven Tabs; liegt er daneben, nimmt Rui den letzten.
    pub active: usize,
}

impl Session {
    /// Lädt die Sitzung. Fehlt die Datei, gibt es eine leere Sitzung. Ist
    /// sie kaputt, wird sie als `session.json.broken` beiseitegelegt statt
    /// beim nächsten Speichern überschrieben – sie kann Text enthalten.
    pub fn load(path: &Path) -> Session {
        let Ok(json) = fs::read_to_string(path) else {
            return Session::default();
        };
        match serde_json::from_str(&json) {
            Ok(session) => session,
            Err(_) => {
                let _ = fs::rename(path, path.with_extension("json.broken"));
                Session::default()
            }
        }
    }

    /// Schreibt die Sitzung atomar: Ein Absturz mitten im Schreiben lässt
    /// die vorige Fassung stehen statt einer halben Datei.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(path, &json, SavePrecondition::Any).map(|_| ())
    }
}

/// Wo Rui seine Dateien ablegt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// Einstellungen und Sitzung.
    pub config_dir: PathBuf,
    /// Hier landen namenlose Tabs als Notizen.
    pub notes_dir: PathBuf,
}

impl Paths {
    /// Beides in einem Ordner, z. B. für Tests.
    pub fn in_dir(dir: &Path) -> Self {
        Paths {
            config_dir: dir.join("config"),
            notes_dir: dir.join("notes"),
        }
    }

    pub fn session_file(&self) -> PathBuf {
        self.config_dir.join("session.json")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config_dir.join("settings.toml")
    }

    /// Eigene Themes (`*.toml` im Rui-Format).
    pub fn themes_dir(&self) -> PathBuf {
        self.config_dir.join("themes")
    }

    /// Der Notizen-Ordner, wenn keiner eingestellt ist: der aus Rui 0.6.x,
    /// sonst `Dokumente/Rui`.
    pub fn default_notes_dir() -> PathBuf {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        legacy_notes_folder().unwrap_or_else(|| dirs::document_dir().unwrap_or(home).join("Rui"))
    }

    /// Die Orte für den angemeldeten Benutzer.
    ///
    /// - Konfiguration: macOS `~/Library/Application Support/Rui`, Linux
    ///   `~/.config/rui`, Windows `%APPDATA%\Rui`; `RUI_CONFIG_DIR` übersteuert.
    /// - Notizen: `notes_folder` aus `settings.toml`, sonst der Notizen-Ordner
    ///   aus Rui 0.6.x, sonst `Dokumente/Rui`; `RUI_NOTES_DIR` übersteuert.
    pub fn for_user() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let config_dir = std::env::var_os("RUI_CONFIG_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let name = if cfg!(target_os = "linux") {
                    "rui"
                } else {
                    "Rui"
                };
                dirs::config_dir()
                    .unwrap_or_else(|| home.join(".config"))
                    .join(name)
            });
        let notes_dir = std::env::var_os("RUI_NOTES_DIR")
            .map(PathBuf::from)
            .or_else(|| settings_notes_folder(&config_dir))
            .unwrap_or_else(Self::default_notes_dir);
        Paths {
            config_dir,
            notes_dir,
        }
    }

    /// Ob `path` eine Notiz ist, also im Notizen-Ordner liegt. Notizen
    /// speichern sich selbst; andere Dateien erst auf `Cmd/Ctrl+S`.
    pub fn is_note(&self, path: &Path) -> bool {
        if path.starts_with(&self.notes_dir) {
            return true;
        }
        // Über Symlinks hinweg (macOS: /var → /private/var).
        match (
            fs::canonicalize(&self.notes_dir),
            path.parent().map(fs::canonicalize),
        ) {
            (Ok(notes), Some(Ok(parent))) => parent.starts_with(notes),
            _ => false,
        }
    }
}

fn settings_notes_folder(config_dir: &Path) -> Option<PathBuf> {
    crate::settings::Settings::load(&config_dir.join("settings.toml"))
        .0
        .notes_folder
}

/// Der Notizen-Ordner aus Rui 0.6.x (Tauri, `ch.gaiching.rui/settings.json`).
/// Wer umsteigt, findet seine Notizen am gewohnten Ort.
fn legacy_notes_folder() -> Option<PathBuf> {
    let file = dirs::config_dir()?
        .join("ch.gaiching.rui")
        .join("settings.json");
    let value: serde_json::Value = serde_json::from_str(&fs::read_to_string(file).ok()?).ok()?;
    let folder = PathBuf::from(value.get("notesFolder")?.as_str()?);
    folder.is_dir().then_some(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sitzung_uebersteht_den_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("cfg/session.json");
        let session = Session {
            tabs: vec![
                TabSession {
                    path: Some("/tmp/a.ps1".into()),
                    unsaved: Some("Grüezi \"Welt\"\n\ttab".into()),
                    cursor: 7,
                    line_ending: Some(LineEnding::Crlf),
                    created_at_ms: 42,
                    ..Default::default()
                },
                TabSession::default(),
            ],
            active: 1,
        };
        session.save(&file).unwrap();
        assert_eq!(Session::load(&file), session);
    }

    #[test]
    fn kaputte_sitzung_wird_beiseitegelegt() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("session.json");
        fs::write(&file, "{ kaputt").unwrap();
        assert_eq!(Session::load(&file), Session::default());
        assert!(dir.path().join("session.json.broken").exists());
        assert!(!file.exists());
    }

    #[test]
    fn fehlende_felder_bekommen_defaults() {
        let s: Session = serde_json::from_str(r#"{ "tabs": [{ "path": "/x.md" }] }"#).unwrap();
        assert_eq!(s.tabs[0].path.as_deref(), Some(Path::new("/x.md")));
        assert_eq!(s.tabs[0].unsaved, None);
        assert_eq!(s.active, 0);
    }

    #[test]
    fn notizen_erkennt_den_ordner() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::in_dir(dir.path());
        fs::create_dir_all(&paths.notes_dir).unwrap();
        assert!(paths.is_note(&paths.notes_dir.join("a.md")));
        assert!(paths.is_note(&paths.notes_dir.join("unten/b.md")));
        assert!(!paths.is_note(&dir.path().join("c.md")));
    }

    #[test]
    fn notizen_ordner_aus_den_einstellungen() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("settings.toml"),
            "notes_folder = \"/irgendwo/notizen\"\n",
        )
        .unwrap();
        assert_eq!(
            settings_notes_folder(dir.path()),
            Some(PathBuf::from("/irgendwo/notizen"))
        );
    }
}
