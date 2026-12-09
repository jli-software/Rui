//! Ruis Theme-Modell: eine kleine Palette aus Rollen statt Hunderten von
//! Einzelfarben.
//!
//! Ein Theme ist eine TOML-Datei mit einem Namen und einer hellen und/oder
//! dunklen Palette. Die App bildet jede Palette auf das Theme von gpui-kit
//! ab (Oberfläche *und* Syntax), deshalb steht im App-Code keine feste Farbe.
//! Die Rollen sind dieselben wie in Rui 0.6.x (`src/theme.ts`), damit sich
//! Sage und spätere Themes (auch aus Omarchy) gleich übertragen lassen.
//!
//! Ein neues Theme: Datei in `core/themes/` anlegen und in [`BUILTIN`]
//! eintragen. Der Test `eingebaute_themes_sind_gueltig` prüft sie alle.

use serde::Deserialize;

/// Eingebaute Themes, per `include_str!` in der Binary.
pub const BUILTIN: &[&str] = &[include_str!("../themes/sage.toml")];

/// Alle Rollen einer Palette, als Hex-Farbe (`#rgb`, `#rrggbb`, `#rrggbbaa`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    // Oberfläche
    /// Hintergrund der Textfläche.
    pub bg: String,
    /// Leisten: Tabs, Statusleiste, Titelleiste.
    pub surface: String,
    /// Was über dem Text liegt: Dialoge, Popups, Hover.
    pub surface_raised: String,
    pub border: String,
    pub text: String,
    /// Gedämpfter Text: Statusleiste, Platzhalter, Klammern.
    pub muted: String,
    /// Akzent: ungespeichert-Marke, aktive Elemente, Knöpfe.
    pub accent: String,
    /// Text auf dem Akzent.
    pub accent_text: String,
    pub selection: String,
    pub active_line: String,
    /// Zeilennummern.
    pub gutter: String,
    /// Zeilennummer der aktiven Zeile.
    pub gutter_active: String,
    pub danger: String,

    // Syntax
    pub keyword: String,
    pub string: String,
    pub number: String,
    pub comment: String,
    /// Funktionen und Befehle, auch PowerShell-Cmdlets.
    pub func: String,
    /// Eingebaute Namen: `$PSScriptRoot`, `self`, Variablen in Shell-Skripten.
    pub builtin: String,
    pub operator: String,
    /// Shebang, Präprozessor, Doku-Kommentare.
    pub meta: String,
    #[serde(rename = "type")]
    pub type_: String,
    pub variable: String,
    /// Markdown-Überschriften.
    pub heading: String,
    pub link: String,
    pub invalid: String,
}

impl Palette {
    /// Alle Rollen mit Namen, z. B. für Prüfungen.
    pub fn roles(&self) -> [(&'static str, &str); 26] {
        [
            ("bg", &self.bg),
            ("surface", &self.surface),
            ("surface_raised", &self.surface_raised),
            ("border", &self.border),
            ("text", &self.text),
            ("muted", &self.muted),
            ("accent", &self.accent),
            ("accent_text", &self.accent_text),
            ("selection", &self.selection),
            ("active_line", &self.active_line),
            ("gutter", &self.gutter),
            ("gutter_active", &self.gutter_active),
            ("danger", &self.danger),
            ("keyword", &self.keyword),
            ("string", &self.string),
            ("number", &self.number),
            ("comment", &self.comment),
            ("func", &self.func),
            ("builtin", &self.builtin),
            ("operator", &self.operator),
            ("meta", &self.meta),
            ("type", &self.type_),
            ("variable", &self.variable),
            ("heading", &self.heading),
            ("link", &self.link),
            ("invalid", &self.invalid),
        ]
    }
}

/// Hell oder dunkel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

/// Ein Theme mit seinen Ausprägungen. Mindestens eine ist vorhanden.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeFamily {
    pub name: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub light: Option<Palette>,
    #[serde(default)]
    pub dark: Option<Palette>,
}

impl ThemeFamily {
    /// Liest und prüft ein Theme aus TOML.
    pub fn parse(source: &str) -> Result<Self, String> {
        let family: Self = toml::from_str(source).map_err(|e| e.to_string())?;
        if family.name.trim().is_empty() {
            return Err("Theme ohne Namen".into());
        }
        if family.light.is_none() && family.dark.is_none() {
            return Err(format!(
                "Theme {:?} hat weder [light] noch [dark]",
                family.name
            ));
        }
        for (appearance, palette) in family.variants() {
            for (role, value) in palette.roles() {
                if parse_hex(value).is_none() {
                    return Err(format!(
                        "Theme {:?} ({appearance:?}): {role} = {value:?} ist keine Hex-Farbe",
                        family.name
                    ));
                }
            }
        }
        Ok(family)
    }

    /// Die vorhandenen Ausprägungen.
    pub fn variants(&self) -> impl Iterator<Item = (Appearance, &Palette)> {
        self.light
            .iter()
            .map(|p| (Appearance::Light, p))
            .chain(self.dark.iter().map(|p| (Appearance::Dark, p)))
    }

    /// Name einer Ausprägung, so wie sie in gpui-kits Registry steht.
    pub fn variant_name(&self, appearance: Appearance) -> String {
        match appearance {
            Appearance::Light => format!("{} Light", self.name),
            Appearance::Dark => format!("{} Dark", self.name),
        }
    }

    /// Die Palette für `wanted`, sonst die andere.
    pub fn palette(&self, wanted: Appearance) -> (Appearance, &Palette) {
        let (first, second) = match wanted {
            Appearance::Light => (&self.light, &self.dark),
            Appearance::Dark => (&self.dark, &self.light),
        };
        match (first, second) {
            (Some(p), _) => (wanted, p),
            (None, Some(p)) => (
                match wanted {
                    Appearance::Light => Appearance::Dark,
                    Appearance::Dark => Appearance::Light,
                },
                p,
            ),
            (None, None) => unreachable!("parse() verlangt eine Ausprägung"),
        }
    }
}

/// Alle eingebauten Themes. Ein kaputtes eingebautes Theme ist ein
/// Programmierfehler, den der Test findet.
pub fn builtin() -> Vec<ThemeFamily> {
    BUILTIN
        .iter()
        .map(|s| ThemeFamily::parse(s).expect("eingebautes Theme ist gültig"))
        .collect()
}

// ---- Farbrechnen ------------------------------------------------------------

/// Eine Farbe als RGBA, Kanäle 0–255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }
}

/// `#rgb`, `#rrggbb` oder `#rrggbbaa`.
pub fn parse_hex(hex: &str) -> Option<Rgba> {
    let text = hex.trim().strip_prefix('#')?;
    if !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&text[i..i + 2], 16).ok();
    match text.len() {
        3 => {
            let d = |i: usize| u8::from_str_radix(&text[i..i + 1], 16).ok().map(|v| v * 17);
            Some(Rgba {
                r: d(0)?,
                g: d(1)?,
                b: d(2)?,
                a: 255,
            })
        }
        6 => Some(Rgba {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
            a: 255,
        }),
        8 => Some(Rgba {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
            a: byte(6)?,
        }),
        _ => None,
    }
}

/// `t = 0` ergibt `a`, `t = 1` ergibt `b`. Ungültige Farben geben `a` zurück.
pub fn mix(a: &str, b: &str, t: f32) -> String {
    let (Some(x), Some(y)) = (parse_hex(a), parse_hex(b)) else {
        return a.to_string();
    };
    let ch = |p: u8, q: u8| {
        (p as f32 + (q as f32 - p as f32) * t)
            .round()
            .clamp(0., 255.) as u8
    };
    Rgba {
        r: ch(x.r, y.r),
        g: ch(x.g, y.g),
        b: ch(x.b, y.b),
        a: ch(x.a, y.a),
    }
    .to_hex()
}

/// Dieselbe Farbe mit Deckkraft `alpha` (0–1).
pub fn with_alpha(color: &str, alpha: f32) -> String {
    match parse_hex(color) {
        Some(c) => c
            .with_alpha((alpha.clamp(0., 1.) * 255.).round() as u8)
            .to_hex(),
        None => color.to_string(),
    }
}

/// Relative Leuchtdichte nach WCAG.
fn luminance(c: Rgba) -> f32 {
    let ch = |v: u8| {
        let s = v as f32 / 255.;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
}

/// WCAG-Kontrastverhältnis, 1 (gleich) bis 21 (Schwarz auf Weiss).
pub fn contrast(a: &str, b: &str) -> f32 {
    let (Some(x), Some(y)) = (parse_hex(a), parse_hex(b)) else {
        return 1.;
    };
    let (x, y) = (luminance(x), luminance(y));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eingebaute_themes_sind_gueltig() {
        let themes = builtin();
        assert!(!themes.is_empty());
        for family in &themes {
            for (appearance, p) in family.variants() {
                // Fliesstext muss gut lesbar sein (WCAG AA: 4.5).
                let c = contrast(&p.text, &p.bg);
                assert!(c >= 4.5, "{} {appearance:?}: text/bg {c:.1}", family.name);
                let c = contrast(&p.accent_text, &p.accent);
                assert!(
                    c >= 3.0,
                    "{} {appearance:?}: accent_text {c:.1}",
                    family.name
                );
                // Gedämpfter Text auf den Leisten: mindestens 3:1.
                let c = contrast(&p.muted, &p.surface);
                assert!(
                    c >= 3.0,
                    "{} {appearance:?}: muted/surface {c:.1}",
                    family.name
                );
            }
        }
    }

    #[test]
    fn sage_hat_beide_auspraegungen_wie_0_6() {
        let sage = builtin().into_iter().find(|f| f.name == "Sage").unwrap();
        assert_eq!(sage.light.as_ref().unwrap().bg, "#f5f7f2");
        assert_eq!(sage.dark.as_ref().unwrap().bg, "#1b211c");
        assert_eq!(sage.variant_name(Appearance::Dark), "Sage Dark");
    }

    #[test]
    fn fehlende_auspraegung_faellt_auf_die_andere() {
        let sage = builtin().remove(0);
        let only_dark = ThemeFamily {
            light: None,
            ..sage
        };
        let (appearance, p) = only_dark.palette(Appearance::Light);
        assert_eq!(appearance, Appearance::Dark);
        assert_eq!(p.bg, "#1b211c");
    }

    #[test]
    fn ungueltige_themes_werden_abgewiesen() {
        assert!(ThemeFamily::parse("name = \"Leer\"").is_err());
        let sage = BUILTIN[0].replace("bg = \"#f5f7f2\"", "bg = \"grün\"");
        let err = ThemeFamily::parse(&sage).unwrap_err();
        assert!(err.contains("bg"), "{err}");
        let extra = format!("{}\nunbekannt = \"#000\"\n", BUILTIN[0]);
        assert!(ThemeFamily::parse(&extra).is_err());
    }

    #[test]
    fn farbrechnen() {
        assert_eq!(parse_hex("#abc").unwrap().to_hex(), "#aabbcc");
        assert_eq!(parse_hex("#11223380").unwrap().a, 0x80);
        assert!(parse_hex("123456").is_none());
        assert_eq!(mix("#000000", "#ffffff", 0.5), "#808080");
        assert_eq!(with_alpha("#ff0000", 0.5), "#ff000080");
        assert!((contrast("#000000", "#ffffff") - 21.).abs() < 0.01);
    }
}
