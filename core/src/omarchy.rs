//! Das aktive Omarchy-Theme als Rui-Theme (aus 0.6.x übernommen).
//!
//! Omarchy legt das gewählte Theme unter `~/.local/state/omarchy/current/`
//! ab: `theme.name` enthält den Slug (`tokyo-night`), die Farben stehen in
//! `colors.toml` des Theme-Ordners – entweder die Nutzerkopie unter
//! `~/.config/omarchy/themes/<slug>` oder die Installation unter
//! `$OMARCHY_PATH/themes/<slug>`. Das ist dieselbe Auflösung wie
//! `omarchy-theme-dir`. Ohne Omarchy fehlt `theme.name`, dann gibt jede
//! Funktion hier `None` zurück.
//!
//! `colors.toml` ist eine Terminal-Palette: Sie sagt, welche Farbe ein
//! Theme für „grün“ hält, aber nicht, ob zwei davon nebeneinander lesbar
//! sind. Die Syntaxfarben übernimmt Rui deshalb, wie das Theme sie meint;
//! die Farben der Oberfläche werden gegen ihren Untergrund geprüft.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::settings::OMARCHY_THEME;
use crate::theme::{
    Palette, ThemeFamily, contrast_text, ensure_contrast, luminance, mix, parse_hex,
};

/// Die Farben aus `colors.toml`. Fehlende Felder sind erlaubt: Nicht jedes
/// Theme pflegt alle.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct OmarchyColors {
    pub mode: Option<String>,
    pub accent: Option<String>,
    pub selection: Option<String>,
    pub muted: Option<String>,

    pub background: Option<String>,
    pub dark_background: Option<String>,
    pub darker_background: Option<String>,
    pub lighter_background: Option<String>,

    pub foreground: Option<String>,
    pub dark_foreground: Option<String>,
    pub light_foreground: Option<String>,
    pub bright_foreground: Option<String>,

    pub red: Option<String>,
    pub yellow: Option<String>,
    pub orange: Option<String>,
    pub green: Option<String>,
    pub cyan: Option<String>,
    pub blue: Option<String>,
    pub magenta: Option<String>,
    pub brown: Option<String>,
}

/// `~/.local/state/omarchy/current`. Bei jedem Themenwechsel schreibt
/// Omarchy hier `theme.name` neu – das ist der Ordner zum Beobachten.
pub fn state_dir(home: &Path) -> PathBuf {
    home.join(".local/state/omarchy/current")
}

fn theme_dir(home: &Path, slug: &str, omarchy_path: Option<&Path>) -> PathBuf {
    let user_copy = home.join(".config/omarchy/themes").join(slug);
    if user_copy.is_dir() {
        return user_copy;
    }
    omarchy_path
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("/usr/share/omarchy"))
        .join("themes")
        .join(slug)
}

/// Läuft Rui unter Omarchy?
pub fn available(home: &Path) -> bool {
    state_dir(home).join("theme.name").is_file()
}

/// Slug und Farben des aktiven Omarchy-Themes.
pub fn current(home: &Path, omarchy_path: Option<&Path>) -> Option<(String, OmarchyColors)> {
    let slug = fs::read_to_string(state_dir(home).join("theme.name")).ok()?;
    let slug = slug.trim().to_string();
    let dir = theme_dir(home, &slug, omarchy_path);
    let text = fs::read_to_string(dir.join("colors.toml")).ok()?;
    let colors = toml::from_str(&text).ok()?;
    Some((slug, colors))
}

/// Das aktive Omarchy-Theme für den angemeldeten Benutzer.
pub fn current_for_user() -> Option<(String, OmarchyColors)> {
    let home = dirs::home_dir()?;
    let omarchy_path = std::env::var_os("OMARCHY_PATH").map(PathBuf::from);
    current(&home, omarchy_path.as_deref())
}

/// Eine Fläche eine Stufe „höher“: im dunklen Theme heller, im hellen dunkler.
fn lift(hex: &str, amount: f32, dark: bool) -> String {
    mix(hex, if dark { "#ffffff" } else { "#000000" }, amount)
}

/// Liegt `candidate` gegenüber `bg` in der Richtung „höher“ und weit genug
/// weg, um als eigene Fläche durchzugehen?
fn lifted(candidate: &str, bg: &str, dark: bool) -> bool {
    let (Some(c), Some(b)) = (parse_hex(candidate), parse_hex(bg)) else {
        return false;
    };
    let diff = luminance(c) - luminance(b);
    diff.abs() > 0.004 && if dark { diff > 0. } else { diff < 0. }
}

/// Nimmt eine Omarchy-Farbe nur, wenn sie eine gültige Hex-Farbe ist.
fn pick(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|v| parse_hex(v).is_some())
}

/// Baut aus den Omarchy-Farben ein Rui-Theme mit einer Ausprägung (hell
/// oder dunkel, wie `mode` es sagt). Fehlende Rollen kommen aus `base`
/// (Sage in derselben Ausprägung).
pub fn theme(colors: &OmarchyColors, base: &ThemeFamily) -> ThemeFamily {
    let dark = colors.mode.as_deref() != Some("light");
    let appearance = if dark {
        crate::theme::Appearance::Dark
    } else {
        crate::theme::Appearance::Light
    };
    let (_, b) = base.palette(appearance);
    let c = colors;
    let bg = pick(&c.background).unwrap_or(&b.bg).to_string();
    let fg = pick(&c.foreground).unwrap_or(&b.text).to_string();

    // Text < Leiste < Dialog, alle in dieselbe Richtung. Omarchys eigener
    // Wert zählt, wenn er in diese Richtung zeigt.
    let hinted = if dark {
        pick(&c.lighter_background)
    } else {
        pick(&c.dark_background)
    };
    let surface = match hinted {
        Some(h) if lifted(h, &bg, dark) => h.to_string(),
        _ => lift(&bg, if dark { 0.07 } else { 0.05 }, dark),
    };
    let surface_raised = if dark {
        lift(&surface, 0.06, true)
    } else {
        mix(&bg, "#ffffff", 0.75)
    };
    let accent = pick(&c.accent).unwrap_or(&b.accent).to_string();
    // `dark_foreground` ist die Kommentarfarbe: im Code richtig gedimmt,
    // für Beschriftungen oft zu leise.
    let dimmed = pick(&c.dark_foreground).unwrap_or(&b.muted).to_string();
    let muted = ensure_contrast(&dimmed, &surface, 4.5, &fg);
    let or = |v: &Option<String>, fallback: &str| pick(v).unwrap_or(fallback).to_string();

    let palette = Palette {
        border: ensure_contrast(pick(&c.muted).unwrap_or(&dimmed), &surface_raised, 1.6, &fg),
        text: fg.clone(),
        muted,
        accent_text: contrast_text(&accent, "#111318", "#ffffff").to_string(),
        accent,
        selection: ensure_contrast(pick(&c.selection).unwrap_or(&b.selection), &bg, 1.5, &fg),
        active_line: surface.clone(),
        gutter: ensure_contrast(&dimmed, &bg, 3., &fg),
        gutter_active: fg.clone(),
        danger: or(&c.red, &b.danger),
        keyword: or(&c.magenta, &b.keyword),
        string: or(&c.green, &b.string),
        number: pick(&c.orange)
            .or(pick(&c.yellow))
            .unwrap_or(&b.number)
            .to_string(),
        comment: dimmed.clone(),
        func: or(&c.blue, &b.func),
        // Cyan trägt hier mehr als nur Links: Cmdlets sind in einem
        // PowerShell-Skript der häufigste Token.
        builtin: or(&c.cyan, &b.builtin),
        operator: pick(&c.brown)
            .or(pick(&c.magenta))
            .unwrap_or(&b.operator)
            .to_string(),
        meta: dimmed,
        type_: or(&c.yellow, &b.type_),
        variable: fg,
        heading: or(&c.blue, &b.heading),
        link: or(&c.cyan, &b.link),
        invalid: or(&c.red, &b.invalid),
        bg,
        surface,
        surface_raised,
    };
    ThemeFamily {
        name: OMARCHY_THEME.into(),
        author: Some("Omarchy".into()),
        license: None,
        light: (!dark).then(|| palette.clone()),
        dark: dark.then_some(palette),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Appearance, builtin, contrast};

    /// Ausschnitt aus Omarchys `tokyo-night/colors.toml`, wortgleich.
    const TOKYO_NIGHT: &str = r##"
accent = "#7aa2f7"
cursor = "#c0caf5"
foreground = "#a9b1d6"
background = "#1a1b26"
selection_foreground = "#c0caf5"
selection_background = "#7aa2f7"

color0 = "#32344a"
"##;

    const MIT_ROLLEN: &str = r##"
mode = "dark"
accent = "#7aa2f7"
selection = "#292e42"
muted = "#414868"
background = "#1a1b26"
dark_background = "#13141c"
darker_background = "#0e0e14"
lighter_background = "#24283b"
foreground = "#a9b1d6"
dark_foreground = "#565f89"
red = "#f7768e"
green = "#9ece6a"
blue = "#7aa2f7"
magenta = "#bb9af7"
cyan = "#7dcfff"
yellow = "#e0af68"
"##;

    fn sage() -> ThemeFamily {
        builtin().remove(0)
    }

    #[test]
    fn zweiwortige_schluessel_kommen_an() {
        let c: OmarchyColors = toml::from_str(MIT_ROLLEN).unwrap();
        assert_eq!(c.dark_foreground.as_deref(), Some("#565f89"));
        assert_eq!(c.lighter_background.as_deref(), Some("#24283b"));
    }

    #[test]
    fn unbekannte_schluessel_stoeren_nicht() {
        let c: OmarchyColors = toml::from_str(TOKYO_NIGHT).unwrap();
        assert_eq!(c.background.as_deref(), Some("#1a1b26"));
        let t = theme(&c, &sage());
        // Kein `mode`: dunkel. Fehlende Syntaxfarben kommen aus Sage.
        let (appearance, p) = t.palette(Appearance::Dark);
        assert_eq!(appearance, Appearance::Dark);
        assert_eq!(p.bg, "#1a1b26");
        assert_eq!(p.keyword, sage().dark.unwrap().keyword);
    }

    #[test]
    fn oberflaeche_bleibt_lesbar() {
        let c: OmarchyColors = toml::from_str(MIT_ROLLEN).unwrap();
        let t = theme(&c, &sage());
        let p = t.dark.as_ref().unwrap();
        assert_eq!(t.name, OMARCHY_THEME);
        assert!(t.light.is_none());
        // Omarchys lighter_background ist heller als der Text: wird Leiste.
        assert_eq!(p.surface, "#24283b");
        // Die Kommentarfarbe wäre auf der Leiste zu leise: nachgezogen.
        assert!(contrast(&p.muted, &p.surface) >= 4.5);
        assert!(contrast(&p.text, &p.bg) >= 4.5);
        assert_eq!(p.keyword, "#bb9af7");
        assert_eq!(p.builtin, "#7dcfff");
        // Das Ergebnis ist ein gültiges Theme.
        let toml_roles: Vec<_> = p.roles().iter().map(|(_, v)| parse_hex(v)).collect();
        assert!(toml_roles.iter().all(Option::is_some));
    }

    #[test]
    fn helles_theme_wird_hell() {
        let c: OmarchyColors =
            toml::from_str("mode = \"light\"\nbackground = \"#ffffff\"\nforeground = \"#222222\"")
                .unwrap();
        let t = theme(&c, &sage());
        assert!(t.dark.is_none());
        let p = t.light.unwrap();
        // Leiste dunkler als der Hintergrund.
        assert!(lifted(&p.surface, "#ffffff", false));
    }

    #[test]
    fn findet_das_aktive_theme() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        assert!(!available(h));
        assert!(current(h, None).is_none());
        std::fs::create_dir_all(state_dir(h)).unwrap();
        std::fs::write(state_dir(h).join("theme.name"), "tokyo-night\n").unwrap();
        // Systeminstallation über OMARCHY_PATH …
        let system = h.join("omarchy");
        std::fs::create_dir_all(system.join("themes/tokyo-night")).unwrap();
        std::fs::write(system.join("themes/tokyo-night/colors.toml"), MIT_ROLLEN).unwrap();
        assert!(available(h));
        let (slug, c) = current(h, Some(&system)).unwrap();
        assert_eq!(slug, "tokyo-night");
        assert_eq!(c.accent.as_deref(), Some("#7aa2f7"));
        // … aber die Nutzerkopie gewinnt.
        let user = h.join(".config/omarchy/themes/tokyo-night");
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join("colors.toml"), "accent = \"#ff0000\"").unwrap();
        let (_, c) = current(h, Some(&system)).unwrap();
        assert_eq!(c.accent.as_deref(), Some("#ff0000"));
    }
}
