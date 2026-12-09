//! Bildet Ruis Paletten (`rui_core::theme`) auf das Theme von gpui-kit ab.
//!
//! gpui-kit liest seine Farben aus JSON-Themes (Zed-Format), die alle
//! Komponenten und der Editor verstehen. Rui baut das nicht nach, sondern
//! erzeugt pro Palette ein solches Theme und setzt es als helles bzw.
//! dunkles Theme von gpui-kit. Rollen,
//! die gpui-kit braucht, die Palette aber nicht kennt (Hover, Scrollbalken),
//! werden hier aus den Rollen abgeleitet – nirgends steht eine feste Farbe.
//!
//! Die App liest Farben danach nur noch über `cx.theme()`.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gpui_kit::component::{Theme, ThemeConfig, ThemeMode};
use gpui_kit::{App, Window, WindowAppearance};
use rui_core::settings::{AppearanceSetting, OMARCHY_THEME};
use rui_core::theme::{Appearance, Palette, ThemeFamily, mix, with_alpha};
use serde_json::{Value, json};

/// Das Theme, mit dem Rui startet.
pub const DEFAULT_THEME: &str = "Sage";

/// Das gpui-kit-Theme (ein Eintrag von `ThemeSet.themes`) zu einer Palette.
pub fn theme_config(family: &ThemeFamily, appearance: Appearance, p: &Palette) -> Value {
    let dark = appearance == Appearance::Dark;
    // „Eine Stufe heller/dunkler“ für Hover und gedrückt.
    let toward = if dark { "#ffffff" } else { "#000000" };
    let hover = mix(&p.surface, toward, 0.05);
    let pressed = mix(&p.surface, toward, 0.10);
    let accent_hover = mix(&p.accent, toward, 0.08);
    let accent_pressed = mix(&p.accent, toward, 0.16);
    let thumb = with_alpha(&p.muted, 0.45);
    let thumb_hover = with_alpha(&p.muted, 0.7);

    // Ein Array statt `json!`: Der Makro stösst bei so vielen Einträgen an
    // die Rekursionsgrenze.
    let colors: Vec<(&str, String)> = vec![
        ("background", p.bg.clone()),
        ("foreground", p.text.clone()),
        ("border", p.border.clone()),
        ("input.border", p.border.clone()),
        ("ring", p.accent.clone()),
        ("caret", p.accent.clone()),
        ("selection.background", p.selection.clone()),
        ("muted.background", p.surface.clone()),
        ("muted.foreground", p.muted.clone()),
        // In gpui-kit ist `accent` die Hover-Fläche in Listen und Menüs.
        ("accent.background", hover.clone()),
        ("accent.foreground", p.text.clone()),
        ("primary.background", p.accent.clone()),
        ("primary.hover.background", accent_hover.clone()),
        ("primary.active.background", accent_pressed.clone()),
        ("primary.foreground", p.accent_text.clone()),
        ("secondary.background", p.surface.clone()),
        ("secondary.hover.background", hover.clone()),
        ("secondary.active.background", pressed.clone()),
        ("secondary.foreground", p.text.clone()),
        ("danger.background", p.danger.clone()),
        ("danger.foreground", p.accent_text.clone()),
        ("link", p.link.clone()),
        ("link.hover", p.link.clone()),
        ("link.active", p.link.clone()),
        ("popover.background", p.surface_raised.clone()),
        ("popover.foreground", p.text.clone()),
        (
            "overlay",
            with_alpha("#000000", if dark { 0.45 } else { 0.25 }),
        ),
        ("list.background", p.surface_raised.clone()),
        ("list.hover.background", hover.clone()),
        ("list.active.background", with_alpha(&p.accent, 0.18)),
        ("list.active.border", p.accent.clone()),
        ("list.even.background", p.surface_raised.clone()),
        ("list.head.background", p.surface.clone()),
        ("list.highlight.foreground", p.accent.clone()),
        ("tab.background", with_alpha(&p.surface, 0.0)),
        ("tab.foreground", p.muted.clone()),
        ("tab.active.background", p.bg.clone()),
        ("tab.active.foreground", p.text.clone()),
        ("tab_bar.background", p.surface.clone()),
        ("tab_bar.segmented.background", p.surface.clone()),
        ("title_bar.background", p.surface.clone()),
        ("title_bar.border", p.border.clone()),
        ("status_bar.background", p.surface.clone()),
        ("status_bar.border", p.border.clone()),
        ("scrollbar.background", with_alpha(&p.bg, 0.0)),
        ("scrollbar.thumb.background", thumb.clone()),
        ("scrollbar.thumb.hover.background", thumb_hover.clone()),
        ("drag_border", p.accent.clone()),
        ("drop_target.background", with_alpha(&p.accent, 0.25)),
        ("window.border", p.border.clone()),
        ("switch.background", p.border.clone()),
        ("skeleton.background", p.surface.clone()),
        ("group_box.background", p.surface.clone()),
        ("group_box.foreground", p.text.clone()),
        ("sidebar.background", p.surface.clone()),
        ("sidebar.foreground", p.text.clone()),
        ("sidebar.border", p.border.clone()),
        ("sidebar.accent.background", hover.clone()),
        ("sidebar.accent.foreground", p.text.clone()),
        ("sidebar.primary.background", p.accent.clone()),
        ("sidebar.primary.foreground", p.accent_text.clone()),
    ];
    let colors: serde_json::Map<String, Value> = colors
        .into_iter()
        .map(|(k, v)| (k.to_string(), Value::String(v)))
        .collect();

    let style = |color: &str| json!({ "color": color });
    let italic = |color: &str| json!({ "color": color, "font_style": "italic" });
    let syntax = json!({
        "attribute": style(&p.type_),
        "boolean": style(&p.number),
        "comment": italic(&p.comment),
        "comment.doc": italic(&p.meta),
        "constant": style(&p.number),
        "constructor": style(&p.type_),
        "embedded": style(&p.text),
        "emphasis": { "color": p.text, "font_style": "italic" },
        "emphasis.strong": { "color": p.text, "font_weight": 700 },
        "enum": style(&p.type_),
        "function": style(&p.func),
        "hint": style(&p.meta),
        "keyword": style(&p.keyword),
        "label": style(&p.func),
        "link_text": style(&p.link),
        "link_uri": italic(&p.link),
        "number": style(&p.number),
        "operator": style(&p.operator),
        "predictive": style(&p.muted),
        "preproc": style(&p.meta),
        "primary": style(&p.text),
        "property": style(&p.variable),
        // Klammern und Trennzeichen bleiben stumm, wie in 0.6.x.
        "punctuation": style(&p.muted),
        "punctuation.bracket": style(&p.muted),
        "punctuation.delimiter": style(&p.muted),
        "punctuation.list_marker": style(&p.accent),
        "punctuation.special": style(&p.muted),
        "string": style(&p.string),
        "string.escape": style(&p.number),
        "string.regex": style(&p.string),
        "string.special": style(&p.string),
        "string.special.symbol": style(&p.number),
        "tag": style(&p.keyword),
        "tag.doctype": style(&p.meta),
        "text.code.span": style(&p.string),
        "text.literal": style(&p.string),
        "title": { "color": p.heading, "font_weight": 600 },
        "type": style(&p.type_),
        "variable": style(&p.variable),
        "variable.special": style(&p.builtin),
        "variant": style(&p.type_),
    });

    json!({
        "name": family.variant_name(appearance),
        "mode": if dark { "dark" } else { "light" },
        "colors": colors,
        "highlight": {
            "editor.background": p.bg,
            "editor.foreground": p.text,
            "editor.active_line.background": p.active_line,
            "editor.line_number": p.gutter,
            "editor.active_line_number": p.gutter_active,
            "editor.invisible": with_alpha(&p.muted, 0.4),
            "editor.gutter.background": p.bg,
            "error": p.danger,
            "deleted": p.danger,
            "created": p.string,
            "modified": p.number,
            "warning": p.number,
            "hint": p.meta,
            "predictive": p.muted,
            "syntax": syntax,
        }
    })
}

/// Ein ganzes gpui-kit-`ThemeSet` (JSON) zu einem Rui-Theme.
#[cfg(test)]
pub fn theme_set(family: &ThemeFamily) -> Value {
    json!({
        "name": family.name,
        "author": family.author,
        "themes": family
            .variants()
            .map(|(appearance, p)| theme_config(family, appearance, p))
            .collect::<Vec<_>>(),
    })
}

/// Alle Themes, die Rui gerade kennt: eingebaute, eigene aus dem
/// Konfigurationsordner und – unter Omarchy – das aktive Omarchy-Theme.
pub struct Themes {
    pub families: Vec<ThemeFamily>,
    /// Kaputte eigene Themes (Datei: Grund).
    pub errors: Vec<String>,
    /// Ordner der eigenen Themes.
    pub dir: PathBuf,
    /// Name des Themes, das gerade angewendet ist (auch in der Vorschau).
    pub active: String,
}

impl gpui_kit::Global for Themes {}

impl Themes {
    pub fn find(&self, name: &str) -> Option<&ThemeFamily> {
        self.families.iter().find(|f| f.name == name)
    }
}

/// Liest alle Themes neu ein: eingebaute, eigene, Omarchy.
fn load(dir: &Path) -> (Vec<ThemeFamily>, Vec<String>) {
    let (own, errors) = rui_core::theme::load_dir(dir);
    let mut families = rui_core::theme::merge(rui_core::theme::builtin(), own);
    if let Some((_, colors)) = rui_core::omarchy::current_for_user() {
        let sage = families[0].clone();
        families.retain(|f| f.name != OMARCHY_THEME);
        families.push(rui_core::omarchy::theme(&colors, &sage));
    }
    (families, errors)
}

/// Lädt die Themes und wendet das aus den Einstellungen an. Danach folgt
/// Rui dem System (hell/dunkel), eigenen Themes und Omarchy live.
pub fn init(dir: PathBuf, cx: &mut App) {
    let (families, errors) = load(&dir);
    for e in &errors {
        eprintln!("Theme nicht geladen: {e}");
    }
    cx.set_global(Themes {
        families,
        errors,
        dir,
        active: String::new(),
    });
    apply(cx);
    watch(cx);
    // Theme oder Hell/Dunkel in den Einstellungen geändert: anwenden.
    let mut last = crate::settings::get(cx).clone();
    cx.observe_global::<crate::settings::AppSettings>(move |cx| {
        let now = crate::settings::get(cx);
        if (&now.theme, now.appearance) != (&last.theme, last.appearance) {
            last = now.clone();
            apply(cx);
        }
    })
    .detach();
}

/// Liest die Themes neu ein (eigene Datei geändert, Omarchy gewechselt)
/// und wendet das eingestellte wieder an.
pub fn reload(cx: &mut App) {
    let dir = cx.global::<Themes>().dir.clone();
    let (families, errors) = load(&dir);
    let themes = cx.global_mut::<Themes>();
    themes.families = families;
    themes.errors = errors;
    apply(cx);
}

/// Wendet Theme und Hell/Dunkel aus den Einstellungen an.
pub fn apply(cx: &mut App) {
    let name = crate::settings::get(cx).theme.clone();
    show(&name, cx);
}

/// Zeigt `name` an, ohne die Einstellung zu ändern (Vorschau). Ein
/// unbekannter Name fällt auf Sage zurück.
pub fn show(name: &str, cx: &mut App) {
    let themes = cx.global::<Themes>();
    let family = themes
        .find(name)
        .or_else(|| themes.find(DEFAULT_THEME))
        .unwrap_or(&themes.families[0])
        .clone();
    let configs: Vec<(Appearance, ThemeConfig)> = family
        .variants()
        .filter_map(|(appearance, p)| {
            serde_json::from_value(theme_config(&family, appearance, p))
                .map_err(|e| eprintln!("Theme {:?}: {e}", family.name))
                .ok()
                .map(|c| (appearance, c))
        })
        .collect();
    let config = |wanted: Appearance| {
        let (appearance, _) = family.palette(wanted);
        configs
            .iter()
            .find(|(a, _)| *a == appearance)
            .map(|(_, c)| Rc::new(c.clone()))
    };
    let (light, dark) = (config(Appearance::Light), config(Appearance::Dark));
    {
        let theme = Theme::global_mut(cx);
        if let Some(light) = light {
            theme.light_theme = light;
        }
        if let Some(dark) = dark {
            theme.dark_theme = dark;
        }
    }
    cx.global_mut::<Themes>().active = family.name.clone();
    sync(None, cx);
}

/// Wendet hell/dunkel an: nach der Einstellung, bei „System“ nach dem
/// Fenster bzw. dem System.
pub fn sync(window: Option<&mut Window>, cx: &mut App) {
    let system = window
        .as_ref()
        .map(|w| w.appearance())
        .unwrap_or_else(|| cx.window_appearance());
    let mode = match crate::settings::get(cx).appearance {
        AppearanceSetting::Light => ThemeMode::Light,
        AppearanceSetting::Dark => ThemeMode::Dark,
        AppearanceSetting::System => match system {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
            _ => ThemeMode::Light,
        },
    };
    // Für Bildschirmfotos und Tests: `RUI_APPEARANCE=dark|light` erzwingt.
    let mode = match std::env::var("RUI_APPEARANCE").as_deref() {
        Ok("dark") => ThemeMode::Dark,
        Ok("light") => ThemeMode::Light,
        _ => mode,
    };
    Theme::change(mode, window, cx);
}

/// Wie oft Rui nachsieht, ob sich eigene Themes oder das Omarchy-Theme
/// geändert haben. Ein paar `stat`-Aufrufe – kein spürbarer Aufwand.
const WATCH_INTERVAL: Duration = Duration::from_millis(1500);

/// Fingerabdruck von allem, was ein Neuladen nötig macht: die Dateien im
/// Theme-Ordner (Name, Grösse, Zeit) und das aktive Omarchy-Theme.
fn fingerprint(dir: &Path) -> Vec<(PathBuf, u64, Option<SystemTime>)> {
    let stat = |p: PathBuf| {
        let meta = std::fs::metadata(&p).ok();
        let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified = meta.and_then(|m| m.modified().ok());
        (p, len, modified)
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|e| e.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    files.sort();
    let mut print: Vec<_> = files.into_iter().map(stat).collect();
    if let Some(home) = dirs::home_dir() {
        let state = rui_core::omarchy::state_dir(&home);
        print.push(stat(state.join("theme.name")));
        // Omarchy ersetzt beim Wechsel den Link `theme` – auch das zählt.
        print.push(stat(state.join("theme/colors.toml")));
    }
    print
}

/// Beobachtet eigene Themes und Omarchy, lädt bei Änderung neu.
fn watch(cx: &mut App) {
    let dir = cx.global::<Themes>().dir.clone();
    cx.spawn(async move |cx| {
        let mut last = fingerprint(&dir);
        loop {
            cx.background_executor().timer(WATCH_INTERVAL).await;
            let d = dir.clone();
            let now = cx
                .background_executor()
                .spawn(async move { fingerprint(&d) })
                .await;
            if now != last {
                last = now;
                cx.update(reload);
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jede_syntaxrolle_von_gpui_kit_hat_eine_farbe() {
        // Die 41 Namen, die gpui-kits Highlighter kennt (registry.rs).
        const NAMES: [&str; 41] = [
            "attribute",
            "boolean",
            "comment",
            "comment.doc",
            "constant",
            "constructor",
            "embedded",
            "emphasis",
            "emphasis.strong",
            "enum",
            "function",
            "hint",
            "keyword",
            "label",
            "link_text",
            "link_uri",
            "number",
            "operator",
            "predictive",
            "preproc",
            "primary",
            "property",
            "punctuation",
            "punctuation.bracket",
            "punctuation.delimiter",
            "punctuation.list_marker",
            "punctuation.special",
            "string",
            "string.escape",
            "string.regex",
            "string.special",
            "string.special.symbol",
            "tag",
            "tag.doctype",
            "text.code.span",
            "text.literal",
            "title",
            "type",
            "variable",
            "variable.special",
            "variant",
        ];
        for family in rui_core::theme::builtin() {
            for (appearance, p) in family.variants() {
                let config = theme_config(&family, appearance, p);
                let syntax = &config["highlight"]["syntax"];
                for name in NAMES {
                    assert!(syntax[name]["color"].is_string(), "{} {name}", family.name);
                }
            }
        }
    }

    #[test]
    fn theme_set_ist_gueltiges_gpui_kit_json() {
        for family in rui_core::theme::builtin() {
            let json = theme_set(&family).to_string();
            let set: gpui_kit::component::ThemeSet =
                serde_json::from_str(&json).expect("gpui-kit liest das Theme");
            assert_eq!(set.themes.len(), family.variants().count());
            assert!(set.themes.iter().all(|t| t.highlight.is_some()));
        }
    }
}
