//! Fensterdekoration pro Plattform (Regeln aus 0.6.x, `decoration.rs`).
//!
//! - macOS: Titelleiste des Systems.
//! - Windows: Ruis eigene Titelleiste, damit sie sich ins Fenster einfügt.
//! - Linux: Tiling-Compositors (Hyprland, Sway, Omarchy) zeichnen keinen
//!   Rahmen, Rui dann auch nicht. Alle anderen Desktops: Titelleiste des
//!   Systems; lehnt der Compositor das ab (GNOME unter Wayland), zeichnet
//!   Rui seine eigene.
//!
//! Die Erkennung hängt an mehreren Umgebungsvariablen, keine allein ist
//! verlässlich. `RUI_DECORATION=native|custom|none` und die Einstellung
//! übersteuern sie. Wirksam wird eine Änderung beim nächsten Start.

use gpui_kit::component::TitleBar;
use gpui_kit::*;
use rui_core::settings::Decoration;

use crate::i18n::t;

/// Aufgelöste Dekoration: nie `Auto`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolved {
    pub mode: Decoration,
    pub reason: &'static str,
}

fn env_mentions(var: &str, needle: &str) -> bool {
    std::env::var(var)
        .map(|v| v.to_ascii_lowercase().contains(needle))
        .unwrap_or(false)
}

/// Tiling-Compositors ohne eigene Fensterdekoration.
fn is_tiling_compositor() -> bool {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
        || std::env::var_os("SWAYSOCK").is_some()
        || [
            "XDG_CURRENT_DESKTOP",
            "XDG_SESSION_DESKTOP",
            "DESKTOP_SESSION",
        ]
        .iter()
        .any(|v| env_mentions(v, "hyprland") || env_mentions(v, "sway"))
        || env_mentions("DESKTOP_SESSION", "omarchy")
}

fn platform_default() -> Resolved {
    if cfg!(target_os = "windows") {
        Resolved {
            mode: Decoration::Custom,
            reason: t("Windows: Rui's title bar", "Windows: Titelleiste von Rui"),
        }
    } else if cfg!(target_os = "macos") {
        Resolved {
            mode: Decoration::Native,
            reason: t("macOS: system title bar", "macOS: Titelleiste des Systems"),
        }
    } else if is_tiling_compositor() {
        Resolved {
            mode: Decoration::None,
            reason: t(
                "tiling compositor (Hyprland/Sway): no frame",
                "Tiling-Compositor (Hyprland/Sway): kein Rahmen",
            ),
        }
    } else {
        Resolved {
            mode: Decoration::Native,
            reason: t(
                "Linux desktop: system title bar",
                "Linux-Desktop: Titelleiste des Systems",
            ),
        }
    }
}

fn parse(value: &str) -> Option<Decoration> {
    match value.trim().to_ascii_lowercase().as_str() {
        "native" => Some(Decoration::Native),
        "custom" => Some(Decoration::Custom),
        "none" => Some(Decoration::None),
        _ => None,
    }
}

/// `RUI_DECORATION` vor der Einstellung vor der Plattform.
pub fn resolve(setting: Decoration) -> Resolved {
    if let Some(mode) = std::env::var("RUI_DECORATION").ok().and_then(|v| parse(&v)) {
        return Resolved {
            mode,
            reason: t("set by RUI_DECORATION", "über RUI_DECORATION erzwungen"),
        };
    }
    if setting != Decoration::Auto {
        return Resolved {
            mode: setting,
            reason: t("chosen in the settings", "in den Einstellungen gewählt"),
        };
    }
    platform_default()
}

/// Hinweis für die Einstellungen.
pub fn describe(auto: Resolved) -> String {
    format!(
        "{}: {}. {}",
        t("Automatic", "Automatisch"),
        auto.reason,
        t("Takes effect after a restart.", "Gilt nach einem Neustart.")
    )
}

/// Fensteroptionen zur Dekoration.
pub fn window_options(resolved: Resolved) -> WindowOptions {
    let base = match resolved.mode {
        Decoration::Custom => TitleBar::window_options(),
        Decoration::None => WindowOptions {
            titlebar: None,
            ..Default::default()
        },
        _ => WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("Rui".into()),
                ..Default::default()
            }),
            ..Default::default()
        },
    };
    WindowOptions {
        // Linux: Server heisst „der Compositor zeichnet“ – Hyprland zeichnet
        // nichts, GNOME lehnt ab (dann zeichnet Rui, siehe `draws_title_bar`).
        window_decorations: Some(match resolved.mode {
            Decoration::Custom => WindowDecorations::Client,
            _ => WindowDecorations::Server,
        }),
        ..base
    }
}

/// Zeichnet Rui im Fenster eine eigene Titelleiste? Bei `custom` immer,
/// bei `native` nur, wenn der Compositor die Systemleiste verweigert.
pub fn draws_title_bar(resolved: Resolved, window: &Window) -> bool {
    match resolved.mode {
        Decoration::Custom => true,
        Decoration::Native => {
            cfg!(target_os = "linux")
                && matches!(window.window_decorations(), Decorations::Client { .. })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    // Kein `use super::*`: gpui-kits Glob brächte GPUIs `test`-Makro mit.
    use super::{Resolved, parse, resolve, window_options};
    use gpui_kit::WindowDecorations;
    use rui_core::settings::Decoration;

    #[test]
    fn einstellung_gewinnt_gegen_plattform() {
        // Ohne RUI_DECORATION (im Test nicht gesetzt).
        if std::env::var_os("RUI_DECORATION").is_some() {
            return;
        }
        assert_eq!(resolve(Decoration::Custom).mode, Decoration::Custom);
        assert_eq!(resolve(Decoration::None).mode, Decoration::None);
        assert_ne!(resolve(Decoration::Auto).mode, Decoration::Auto);
    }

    #[test]
    fn werte_aus_der_umgebung() {
        assert_eq!(parse(" None "), Some(Decoration::None));
        assert_eq!(parse("custom"), Some(Decoration::Custom));
        assert_eq!(parse("auto"), None);
    }

    #[test]
    fn eigene_leiste_heisst_clientseitig() {
        let o = window_options(Resolved {
            mode: Decoration::Custom,
            reason: "",
        });
        assert!(matches!(
            o.window_decorations,
            Some(WindowDecorations::Client)
        ));
        assert!(o.titlebar.is_some_and(|t| t.appears_transparent));
        let o = window_options(Resolved {
            mode: Decoration::None,
            reason: "",
        });
        assert!(o.titlebar.is_none());
    }
}
