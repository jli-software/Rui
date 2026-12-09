//! Die Einstellungen zur Laufzeit: ein `Global` mit dem Stand aus
//! `settings.toml`. Jede Änderung geht über [`update`]: Sie speichert die
//! Datei und setzt den Global neu, worauf Fenster und Theme reagieren
//! (`cx.observe_global::<AppSettings>`).

use std::path::PathBuf;

use gpui_kit::{App, Global};
use rui_core::settings::{Settings, UiLanguage};

pub struct AppSettings {
    pub value: Settings,
    pub path: PathBuf,
    /// Lesefehler beim Start (kaputte Datei), für die Statusleiste.
    pub error: Option<String>,
}

impl Global for AppSettings {}

/// Liest `settings.toml` und legt den Global an. Setzt auch die Sprache.
pub fn init(path: PathBuf, cx: &mut App) {
    let (value, error) = Settings::load(&path);
    crate::i18n::set(resolve_language(value.language));
    cx.set_global(AppSettings { value, path, error });
}

pub fn get(cx: &App) -> &Settings {
    &cx.global::<AppSettings>().value
}

/// Ändert die Einstellungen und speichert sie sofort. Ein Schreibfehler
/// kommt zurück; die Änderung gilt trotzdem für diese Sitzung.
pub fn update(cx: &mut App, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
    let global = cx.global::<AppSettings>();
    let mut value = global.value.clone();
    change(&mut value);
    let value = value.sanitized();
    if value == global.value {
        return Ok(());
    }
    let result = value.save(&global.path);
    crate::i18n::set(resolve_language(value.language));
    let path = global.path.clone();
    cx.set_global(AppSettings {
        value,
        path,
        error: None,
    });
    result
}

/// `Auto` nach der Systemsprache.
pub fn resolve_language(setting: UiLanguage) -> crate::i18n::Lang {
    use crate::i18n::Lang;
    match setting {
        UiLanguage::De => Lang::De,
        UiLanguage::En => Lang::En,
        UiLanguage::Auto => {
            if rui_core::settings::system_is_german(sys_locale::get_locale().as_deref()) {
                Lang::De
            } else {
                Lang::En
            }
        }
    }
}
