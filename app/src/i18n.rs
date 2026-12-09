//! Oberflächensprache: Englisch oder Deutsch.
//!
//! Bewusst ohne Schlüssel und Übersetzungsdateien: Jeder Text steht an
//! seiner Stelle in beiden Sprachen, `t("Save", "Speichern")`. Bei zwei
//! Sprachen und einer kleinen App ist das am leichtesten zu lesen und
//! kann nicht auseinanderlaufen.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    De,
}

#[cfg(not(test))]
static LANG: AtomicU8 = AtomicU8::new(0);

// Tests laufen parallel in eigenen Threads: Jeder bekommt seine eigene
// Sprache, sonst schaltet ein Test dem anderen die Texte um.
#[cfg(test)]
thread_local! {
    static LANG: AtomicU8 = const { AtomicU8::new(1) };
}

pub fn set(lang: Lang) {
    let v = match lang {
        Lang::En => 0,
        Lang::De => 1,
    };
    #[cfg(not(test))]
    LANG.store(v, Ordering::Relaxed);
    #[cfg(test)]
    LANG.with(|l| l.store(v, Ordering::Relaxed));
}

pub fn get() -> Lang {
    #[cfg(not(test))]
    let v = LANG.load(Ordering::Relaxed);
    #[cfg(test)]
    let v = LANG.with(|l| l.load(Ordering::Relaxed));
    if v == 1 { Lang::De } else { Lang::En }
}

/// Der Text in der aktiven Sprache.
pub fn t(en: &'static str, de: &'static str) -> &'static str {
    match get() {
        Lang::En => en,
        Lang::De => de,
    }
}

/// Ein Text in beiden Sprachen, z. B. in statischen Tabellen.
#[derive(Debug, Clone, Copy)]
pub struct Text {
    pub en: &'static str,
    pub de: &'static str,
}

impl Text {
    pub fn get(&self) -> &'static str {
        t(self.en, self.de)
    }
}

/// Macht einen Fehler aus `rui-core` lesbar: Codes (`FILE_CHANGED`,
/// `LARGE_FILE:…`) werden zu Sätzen, deutsche Kernmeldungen bekommen auf
/// Englisch ihre Übersetzung. Unbekanntes (meist Systemfehler) bleibt.
pub fn error(e: impl Into<String>) -> String {
    let e = e.into();
    let (code, arg) = e.split_once(':').unwrap_or((e.as_str(), ""));
    match code {
        "FILE_CHANGED" => {
            return t(
                "Not saved: the file was changed outside Rui",
                "Nicht gespeichert: Die Datei wurde von aussen geändert",
            )
            .into();
        }
        "FILE_CHANGED_DURING_READ" => {
            return t(
                "The file changed while reading – please try again",
                "Die Datei hat sich beim Lesen geändert – bitte nochmals",
            )
            .into();
        }
        "LARGE_FILE" => {
            let mb = arg.parse::<u64>().unwrap_or(0) / (1024 * 1024);
            return format!("{} ({mb} MB)", t("File too large", "Datei zu gross"));
        }
        "ENCODING_UNREPRESENTABLE" => {
            return format!(
                "{} {arg}",
                t(
                    "Not saved: the text has characters that do not exist in",
                    "Nicht gespeichert: Der Text enthält Zeichen, die es nicht gibt in"
                )
            );
        }
        _ => {}
    }
    if get() == Lang::De {
        return e;
    }
    const EN: &[(&str, &str)] = &[
        (
            "Der Name darf nicht leer sein.",
            "The name must not be empty.",
        ),
        (
            "Der Name darf keinen Pfad enthalten.",
            "The name must not contain a path.",
        ),
        (
            "Im Namen sind < > : \" | ? * nicht erlaubt.",
            "< > : \" | ? * are not allowed in a name.",
        ),
        (
            "Im Namen stehen unsichtbare Steuerzeichen.",
            "The name contains invisible control characters.",
        ),
        (
            "Der Name darf nicht nur aus Punkten bestehen.",
            "The name must not consist of dots only.",
        ),
        (" ist ein Verzeichnis.", " is a folder."),
        (
            " unterstützt keine Byte Order Mark.",
            " does not support a byte order mark.",
        ),
        (": zu viele Symlink-Ebenen.", ": too many symlink levels."),
        (
            " gibt es in diesem Ordner bereits.",
            " already exists in this folder.",
        ),
    ];
    let mut out = e;
    for (de, en) in EN {
        if out.contains(de) {
            out = out.replace(de, en).replace(['„', '“'], "\"");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fehler_werden_lesbar() {
        set(Lang::En);
        assert_eq!(error("LARGE_FILE:52428800"), "File too large (50 MB)");
        assert!(error("ENCODING_UNREPRESENTABLE:windows-1252").ends_with("windows-1252"));
        assert_eq!(
            error("„a.md“ gibt es in diesem Ordner bereits."),
            "\"a.md\" already exists in this folder."
        );
        assert_eq!(error("/x: Permission denied"), "/x: Permission denied");
        set(Lang::De);
        assert_eq!(
            error("FILE_CHANGED"),
            "Nicht gespeichert: Die Datei wurde von aussen geändert"
        );
        assert_eq!(
            error("Der Name darf nicht leer sein."),
            "Der Name darf nicht leer sein."
        );
    }
}
