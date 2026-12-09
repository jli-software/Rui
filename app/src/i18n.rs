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
