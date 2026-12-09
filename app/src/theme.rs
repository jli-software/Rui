//! Bildet Ruis Paletten (`rui_core::theme`) auf das Theme von gpui-kit ab.
//!
//! gpui-kit hat schon eine Theme-Registry mit JSON-Themes (Zed-Format), die
//! alle Komponenten und der Editor lesen. Rui baut sie nicht nach, sondern
//! erzeugt pro Palette ein solches JSON-Theme und lädt es dort hinein. Rollen,
//! die gpui-kit braucht, die Palette aber nicht kennt (Hover, Scrollbalken),
//! werden hier aus den Rollen abgeleitet – nirgends steht eine feste Farbe.
//!
//! Die App liest Farben danach nur noch über `cx.theme()`.

use gpui_kit::component::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::{App, Window, WindowAppearance};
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

/// Das aktive Theme (Name der Familie). Ein `Global`, damit Statusleiste
/// und spätere Einstellungen es lesen können.
#[allow(dead_code)] // Gelesen ab Etappe 3 (Theme-Wechsel).
pub struct ActiveTheme {
    pub family: ThemeFamily,
}

impl gpui_kit::Global for ActiveTheme {}

/// Lädt die eingebauten Themes in gpui-kits Registry, aktiviert `name` und
/// folgt danach dem System (hell/dunkel).
pub fn init(name: &str, cx: &mut App) {
    let families = rui_core::theme::builtin();
    let registry = ThemeRegistry::global_mut(cx);
    for family in &families {
        let json = theme_set(family).to_string();
        if let Err(e) = registry.load_themes_from_str(&json) {
            eprintln!("Theme {:?} nicht geladen: {e}", family.name);
        }
    }
    let family = families
        .into_iter()
        .find(|f| f.name == name)
        .or_else(|| rui_core::theme::builtin().into_iter().next())
        .expect("mindestens ein eingebautes Theme");
    activate(family, cx);
}

/// Setzt `family` für hell und dunkel und wendet es nach System-Hell/Dunkel an.
pub fn activate(family: ThemeFamily, cx: &mut App) {
    let registry = ThemeRegistry::global(cx);
    let light = family.palette(Appearance::Light).0;
    let dark = family.palette(Appearance::Dark).0;
    let light = registry
        .themes()
        .get(family.variant_name(light).as_str())
        .cloned();
    let dark = registry
        .themes()
        .get(family.variant_name(dark).as_str())
        .cloned();
    {
        let theme = Theme::global_mut(cx);
        if let Some(light) = light {
            theme.light_theme = light;
        }
        if let Some(dark) = dark {
            theme.dark_theme = dark;
        }
    }
    cx.set_global(ActiveTheme { family });
    sync(None, cx);
}

/// Wendet hell/dunkel nach dem System an (bzw. nach dem Fenster).
pub fn sync(window: Option<&mut Window>, cx: &mut App) {
    let appearance = window
        .as_ref()
        .map(|w| w.appearance())
        .unwrap_or_else(|| cx.window_appearance());
    let mode = match appearance {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
        _ => ThemeMode::Light,
    };
    // Für Bildschirmfotos und Tests: `RUI_APPEARANCE=dark|light` erzwingt.
    let mode = match std::env::var("RUI_APPEARANCE").as_deref() {
        Ok("dark") => ThemeMode::Dark,
        Ok("light") => ThemeMode::Light,
        _ => mode,
    };
    Theme::change(mode, window, cx);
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
