//! Dateiliste und Fuzzy-Suche für Quick Open (`Cmd/Ctrl+O`).
//!
//! Aus 0.6.x übernommen (`src-tauri/src/quick_open.rs`, `src/palette.ts`).
//! Der Systemdialog bleibt für beliebige Pfade zuständig; diese Liste ist
//! für den schnellen Wechsel zwischen Dateien, die man beim Arbeiten
//! wirklich aufmacht: Notizen, Scripts, Quelltext und Logs aus dem
//! Notizen-Ordner und dem Ordner der offenen Datei, neueste zuerst.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::language::LANGUAGES;

/// Wie tief die Suche steigt. Schützt vor einem Ordner nahe der Wurzel.
const MAX_DEPTH: usize = 12;

/// Obergrenze für die Liste. Darüber hilft Scrollen nicht mehr – man filtert.
pub const MAX_FILES: usize = 20_000;

/// Ordner, die fast nie das Gesuchte enthalten, aber sehr viel davon.
/// Ordner mit führendem Punkt (`.git`, `.venv` …) fallen generisch weg.
const SKIPPED_DIRS: [&str; 10] = [
    "node_modules",
    "target",
    "dist",
    "build",
    "out",
    "bin",
    "obj",
    "vendor",
    "venv",
    "__pycache__",
];

/// Dateien ohne Endung, die trotzdem Text sind.
const BARE_NAMES: [&str; 7] = [
    "dockerfile",
    "makefile",
    "license",
    "licence",
    "readme",
    "changelog",
    "authors",
];

/// Weitere Textendungen ohne eigene Sprache.
const EXTRA_EXTENSIONS: [&str; 6] = ["ini", "conf", "cfg", "env", "properties", "reg"];

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    /// Pfad relativ zum durchsuchten Ordner, für die Anzeige.
    pub relative: String,
    pub modified_ms: u64,
    /// Kleingeschrieben, einmal beim Laden – nicht bei jedem Tastendruck.
    name_lower: String,
    relative_lower: String,
}

/// Alle Endungen, die Rui als Text kennt.
fn known_extensions() -> HashSet<&'static str> {
    LANGUAGES
        .iter()
        .flat_map(|l| l.extensions.iter().copied())
        .chain(EXTRA_EXTENSIONS)
        .collect()
}

/// Durchsucht mehrere Ordner. Ein unlesbarer oder fehlender Ordner leert
/// die Liste nicht; Ordner dürfen ineinander liegen (keine Dubletten).
pub fn scan(folders: &[PathBuf]) -> Vec<FileEntry> {
    let wanted = known_extensions();
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    for root in folders {
        if root.is_dir() {
            collect(root, root, &wanted, 0, &mut seen, &mut files);
        }
    }
    files.sort_by(|a, b| {
        b.modified_ms
            .cmp(&a.modified_ms)
            .then_with(|| a.relative_lower.cmp(&b.relative_lower))
    });
    files
}

fn collect(
    root: &Path,
    dir: &Path,
    wanted: &HashSet<&str>,
    depth: usize,
    seen: &mut HashSet<String>,
    files: &mut Vec<FileEntry>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if files.len() >= MAX_FILES {
            return;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        // Symlink-Ordner werden nicht verfolgt: Ein Link nach oben liesse
        // die Suche sonst endlos laufen.
        if file_type.is_dir() {
            if depth < MAX_DEPTH && !is_skipped_dir(&name) {
                collect(root, &path, wanted, depth + 1, seen, files);
            }
            continue;
        }
        if !file_type.is_file() || !is_text_file(&name, wanted) {
            continue;
        }
        // Windows vergleicht Pfade ohne Gross-/Kleinschreibung; für die
        // Dublettenprüfung reicht das überall.
        if !seen.insert(path.to_string_lossy().to_lowercase()) {
            continue;
        }
        let modified_ms = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned();
        files.push(FileEntry {
            name_lower: name.to_lowercase(),
            relative_lower: relative.to_lowercase(),
            path,
            name,
            relative,
            modified_ms,
        });
    }
}

fn is_skipped_dir(name: &str) -> bool {
    name.starts_with('.') || SKIPPED_DIRS.contains(&name.to_ascii_lowercase().as_str())
}

/// Ob eine Datei in die Liste gehört. Neben der Endung zählt der Name: Ein
/// rotiertes `deploy.log.3` hat keine brauchbare Endung mehr.
fn is_text_file(name: &str, wanted: &HashSet<&str>) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.contains(".log") {
        return true;
    }
    match lower.rsplit_once('.') {
        None => BARE_NAMES.contains(&lower.as_str()),
        Some((_, ext)) => wanted.contains(ext),
    }
}

/// Punktzahl für `needle` in `haystack`, beide schon kleingeschrieben.
/// 0 heisst: passt nicht. Ein zusammenhängender Treffer schlägt jede
/// verstreute Folge; früher ist besser.
pub fn fuzzy_score(needle: &str, haystack: &str) -> u32 {
    if needle.is_empty() {
        return 1;
    }
    if let Some(direct) = haystack.find(needle) {
        return 1000u32.saturating_sub(direct as u32).max(500);
    }
    let mut rest = haystack.char_indices().peekable();
    let mut points = 0i64;
    let mut streak = 0i64;
    let mut expected = 0usize;
    for ch in needle.chars() {
        let mut gap = 0i64;
        loop {
            let Some((at, c)) = rest.next() else {
                return 0;
            };
            if c == ch {
                streak = if at == expected { streak + 1 } else { 0 };
                expected = at + c.len_utf8();
                break;
            }
            gap += 1;
        }
        points += 10 + streak * 5 - gap.min(10);
    }
    points.clamp(1, 499) as u32
}

/// Bonus für Treffer im Dateinamen statt nur im Pfad.
const NAME_BONUS: u32 = 2000;

/// Die Einträge, die zu `query` passen, beste zuerst (bei Gleichstand
/// neueste zuerst, wie die Liste ohnehin sortiert ist). Höchstens `limit`.
pub fn rank(query: &str, files: &[FileEntry], limit: usize) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return (0..files.len().min(limit)).collect();
    }
    let mut scored: Vec<(u32, usize)> = files
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let name = fuzzy_score(&query, &f.name_lower);
            let score = if name > 0 {
                name + NAME_BONUS
            } else {
                fuzzy_score(&query, &f.relative_lower)
            };
            (score > 0).then_some((score, i))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().take(limit).map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn findet_notizen_scripts_und_quelltext_rekursiv() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let nested = root.join("Unterordner");
        fs::create_dir_all(&nested).unwrap();
        fs::write(root.join("Heute.md"), "# Heute").unwrap();
        fs::write(nested.join("Idee.TXT"), "Idee").unwrap();
        fs::write(root.join("main.rs"), "fn main() {}").unwrap();
        fs::write(root.join("Deploy.ps1"), "Write-Host").unwrap();
        fs::write(root.join("bild.png"), "kein Text").unwrap();

        let files = scan(&[root.to_path_buf()]);
        let mut relative: Vec<_> = files.iter().map(|f| f.relative.as_str()).collect();
        relative.sort_unstable();
        assert_eq!(relative.len(), 4, "{relative:?}");
        assert!(relative.contains(&"Heute.md"));
        assert!(relative.iter().any(|p| p.ends_with("Idee.TXT")));
        assert!(!relative.iter().any(|p| p.ends_with("bild.png")));
        assert!(files.iter().all(|f| f.path.is_absolute()));
    }

    #[test]
    fn ueberspringt_baukram_und_dubletten() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("node_modules")).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(root.join("Unten")).unwrap();
        fs::write(root.join("node_modules/index.rs"), "").unwrap();
        fs::write(root.join(".git/COMMIT_EDITMSG.txt"), "").unwrap();
        fs::write(root.join("Notiz.md"), "").unwrap();
        fs::write(root.join("Unten/Unten.md"), "").unwrap();
        // Der zweite Ordner liegt im ersten, den dritten gibt es nicht.
        let files = scan(&[root.to_path_buf(), root.join("Unten"), root.join("Weg")]);
        assert_eq!(files.len(), 2);
    }

    #[test]
    fn rotierte_logdateien_und_endungslose() {
        let wanted = known_extensions();
        assert!(is_text_file("deploy.log.3", &wanted));
        assert!(is_text_file("README", &wanted));
        assert!(is_text_file("profil.ps1", &wanted));
        assert!(!is_text_file("rui.exe", &wanted));
        assert!(!is_text_file("werkzeug", &wanted));
    }

    #[test]
    fn fuzzy_bewertung() {
        assert!(fuzzy_score("dep", "deploy.ps1") > fuzzy_score("dep", "my-deploy.ps1"));
        assert!(fuzzy_score("dply", "deploy.ps1") > 0);
        assert_eq!(fuzzy_score("xyz", "deploy.ps1"), 0);
        // Zusammenhängend schlägt verstreut.
        assert!(fuzzy_score("ps1", "deploy.ps1") > fuzzy_score("dps", "deploy.ps1"));
        // Umlaute zählen als ein Zeichen.
        assert!(fuzzy_score("zrh", "zürich.md") > 0);
    }

    #[test]
    fn name_vor_pfad_und_neueste_zuerst() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("deploy")).unwrap();
        fs::write(root.join("deploy/readme.md"), "").unwrap();
        fs::write(root.join("Deploy.ps1"), "").unwrap();
        let files = scan(&[root.to_path_buf()]);
        let hits = rank("deploy", &files, 10);
        assert_eq!(files[hits[0]].name, "Deploy.ps1");
        assert_eq!(hits.len(), 2);
        assert_eq!(rank("", &files, 1).len(), 1);
    }
}
