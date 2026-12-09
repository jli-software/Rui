//! Einstellungen (`settings.toml` im Konfigurationsordner).
//!
//! Grundsatz aus 0.6.x: Die Vorgaben leben im Code, nicht in der Datei.
//! Gespeichert wird nur, was vom Standard abweicht, und jedes Feld ist
//! `#[serde(default)]`. So bekommen bestehende Installationen neue Optionen
//! und geänderte Vorgaben von selbst, statt an einer alten Datei zu hängen.
//! Unbekannte Schlüssel (von einer neueren Rui-Version) bleiben beim
//! Speichern erhalten.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::document::{SavePrecondition, write_atomic};

/// Sprache der Oberfläche.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiLanguage {
    /// Nach der Systemsprache: Deutsch, wenn sie deutsch ist, sonst Englisch.
    #[default]
    Auto,
    En,
    De,
}

/// Hell, dunkel oder wie das System.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppearanceSetting {
    #[default]
    System,
    Light,
    Dark,
}

/// Fensterdekoration, wie in 0.6.x.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decoration {
    /// Rui entscheidet nach Plattform: macOS und Linux-Desktops nativ,
    /// Windows mit eigener Titelleiste, Tiling-Compositors ohne Rahmen.
    #[default]
    Auto,
    Native,
    Custom,
    None,
}

/// Endung neuer Notizen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoteExtension {
    #[default]
    Md,
    Txt,
}

impl NoteExtension {
    pub fn as_str(self) -> &'static str {
        match self {
            NoteExtension::Md => "md",
            NoteExtension::Txt => "txt",
        }
    }
}

/// Theme-Name, der das aktive Omarchy-Theme live übernimmt (nur Linux).
pub const OMARCHY_THEME: &str = "Omarchy";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // --- Allgemein ---
    pub language: UiLanguage,
    pub decoration: Decoration,

    // --- Darstellung ---
    /// Name eines Themes (eingebaut, eigenes oder `Omarchy`).
    pub theme: String,
    pub appearance: AppearanceSetting,
    /// Leer: die Standardschrift von Rui.
    pub font_family: String,
    pub font_size: f32,
    pub line_numbers: bool,
    pub word_wrap: bool,

    // --- Eingabe ---
    pub tab_size: u8,
    /// Tab-Taste fügt Leerzeichen ein.
    pub insert_spaces: bool,

    // --- Notizen ---
    /// Hier landen namenlose Tabs. Leer: Standardort (siehe `Paths`).
    pub notes_folder: Option<PathBuf>,
    pub note_extension: NoteExtension,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: UiLanguage::Auto,
            decoration: Decoration::Auto,
            theme: "Sage".into(),
            appearance: AppearanceSetting::System,
            font_family: String::new(),
            font_size: 14.0,
            line_numbers: true,
            word_wrap: true,
            tab_size: 4,
            insert_spaces: true,
            notes_folder: None,
            note_extension: NoteExtension::Md,
        }
    }
}

impl Settings {
    /// Grenzen, die die Oberfläche auch so setzt; eine von Hand verbogene
    /// Datei soll Rui nicht unbedienbar machen.
    pub fn sanitized(mut self) -> Self {
        if !self.font_size.is_finite() {
            self.font_size = Settings::default().font_size;
        }
        self.font_size = self.font_size.clamp(8.0, 40.0);
        self.tab_size = self.tab_size.clamp(1, 16);
        if self.theme.trim().is_empty() {
            self.theme = Settings::default().theme;
        }
        if self
            .notes_folder
            .as_ref()
            .is_some_and(|p| p.as_os_str().is_empty())
        {
            self.notes_folder = None;
        }
        self
    }

    /// Liest `path`. Fehlt die Datei, gelten die Vorgaben. Ist sie kaputt,
    /// gelten ebenfalls die Vorgaben, und der Fehler kommt mit zurück –
    /// überschrieben wird sie erst, wenn jemand eine Einstellung ändert.
    pub fn load(path: &Path) -> (Settings, Option<String>) {
        let Ok(text) = fs::read_to_string(path) else {
            return (Settings::default(), None);
        };
        match toml::from_str::<Settings>(&text) {
            Ok(s) => (s.sanitized(), None),
            Err(e) => (
                Settings::default(),
                Some(format!("{}: {}", path.display(), e.message())),
            ),
        }
    }

    /// Schreibt nur die Abweichungen vom Standard, atomar. Schlüssel, die
    /// Rui nicht kennt, bleiben stehen.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut table = fs::read_to_string(path)
            .ok()
            .and_then(|t| t.parse::<toml::Table>().ok())
            .unwrap_or_default();
        let current = toml::Table::try_from(self).map_err(|e| e.to_string())?;
        let defaults = toml::Table::try_from(Settings::default()).map_err(|e| e.to_string())?;
        for key in FIELDS {
            match current.get(*key) {
                Some(value) if defaults.get(*key) != Some(value) => {
                    table.insert((*key).to_string(), value.clone());
                }
                _ => {
                    table.remove(*key);
                }
            }
        }
        let text = format!(
            "# Rui – Einstellungen. Hier steht nur, was vom Standard abweicht.\n{}",
            toml::to_string(&table).map_err(|e| e.to_string())?
        );
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        write_atomic(path, text.as_bytes(), SavePrecondition::Any).map(|_| ())
    }
}

/// Alle Felder von [`Settings`], wie sie in der Datei heissen.
const FIELDS: &[&str] = &[
    "language",
    "decoration",
    "theme",
    "appearance",
    "font_family",
    "font_size",
    "line_numbers",
    "word_wrap",
    "tab_size",
    "insert_spaces",
    "notes_folder",
    "note_extension",
];

/// Deutsch oder Englisch nach der Systemsprache (`de`, `de-CH` …).
pub fn system_is_german(locale: Option<&str>) -> bool {
    locale.is_some_and(|l| l.to_ascii_lowercase().starts_with("de"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_abweichungen_landen_in_der_datei() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let s = Settings {
            theme: "Nord".into(),
            font_size: 16.0,
            ..Settings::default()
        };
        s.save(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("theme = \"Nord\""), "{text}");
        assert!(text.contains("font_size = 16"), "{text}");
        assert!(!text.contains("tab_size"), "{text}");
        assert_eq!(Settings::load(&path).0, s);
        // Zurück auf den Standard: Der Schlüssel verschwindet wieder.
        Settings::default().save(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("theme"), "{text}");
    }

    #[test]
    fn unbekannte_schluessel_bleiben_erhalten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "aus_der_zukunft = true\ntheme = \"Nord\"\n").unwrap();
        let (s, err) = Settings::load(&path);
        assert!(err.is_none());
        assert_eq!(s.theme, "Nord");
        Settings {
            font_size: 12.0,
            ..s
        }
        .save(&path)
        .unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("aus_der_zukunft = true"), "{text}");
        assert!(text.contains("theme = \"Nord\""), "{text}");
    }

    #[test]
    fn kaputte_datei_gibt_vorgaben_und_fehler() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "font_size = \"riesig\"").unwrap();
        let (s, err) = Settings::load(&path);
        assert_eq!(s, Settings::default());
        assert!(err.unwrap().contains("settings.toml"));
        // Die Datei bleibt unberührt, bis jemand speichert.
        assert_eq!(fs::read_to_string(&path).unwrap(), "font_size = \"riesig\"");
    }

    #[test]
    fn werte_werden_begrenzt() {
        let s = Settings {
            font_size: 300.0,
            tab_size: 0,
            theme: " ".into(),
            notes_folder: Some(PathBuf::new()),
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(s.font_size, 40.0);
        assert_eq!(s.tab_size, 1);
        assert_eq!(s.theme, "Sage");
        assert_eq!(s.notes_folder, None);
    }

    #[test]
    fn alte_datei_mit_nur_notizen_ordner_laedt() {
        // So sah settings.toml bis alpha.4 aus.
        let s: Settings = toml::from_str("notes_folder = \"/irgendwo\"\n").unwrap();
        assert_eq!(s.notes_folder, Some(PathBuf::from("/irgendwo")));
        assert_eq!(s.theme, "Sage");
    }

    #[test]
    fn felderliste_ist_vollstaendig() {
        let table = toml::Table::try_from(Settings {
            notes_folder: Some("/x".into()),
            ..Settings::default()
        })
        .unwrap();
        let mut keys: Vec<_> = table.keys().map(String::as_str).collect();
        keys.sort();
        let mut fields = FIELDS.to_vec();
        fields.sort();
        assert_eq!(keys, fields);
    }

    #[test]
    fn systemsprache() {
        assert!(system_is_german(Some("de-CH")));
        assert!(system_is_german(Some("de_DE.UTF-8")));
        assert!(!system_is_german(Some("en-US")));
        assert!(!system_is_german(None));
    }
}
