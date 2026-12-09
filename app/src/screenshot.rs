//! Bildschirmfoto ohne Bildschirm (`--features screenshot`).
//!
//! `RUI_SCREENSHOT=bild.png rui datei` rendert das Fenster direkt in eine
//! Textur und speichert sie, dann beendet sich Rui. Das geht auch bei
//! gesperrtem Bildschirm oder über eine Fernverbindung, wo macOS keine
//! Bilder liefert. `RUI_APPEARANCE=dark|light` wählt hell oder dunkel,
//! `RUI_SHOT_ACTION=unsaved|goto|search|quickopen|rename|theme|settings` öffnet vorher
//! einen Dialog. Ohne `RUI_CONFIG_DIR` läuft Rui dabei in einem leeren
//! Ordner (keine echte Sitzung).

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::*;

use crate::Rui;
use crate::files::After;

pub fn after_open(
    opened: Task<anyhow::Result<(AnyWindowHandle, Entity<Rui>)>>,
    target: PathBuf,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        let result = async {
            let (window, rui) = opened.await?;
            let action = std::env::var("RUI_SHOT_ACTION").unwrap_or_default();
            if !action.is_empty() {
                cx.update_window(window, |_, window, cx| {
                    rui.update(cx, |this, cx| match action.as_str() {
                        "unsaved" => {
                            this.tab_mut().dirty = true;
                            let id = this.tab().id;
                            this.ask_unsaved(After::Close(id), window, cx);
                        }
                        "goto" => window.dispatch_action(Box::new(crate::GoToLine), cx),
                        "search" => window.dispatch_action(Box::new(crate::ShowSearch), cx),
                        "quickopen" => window.dispatch_action(Box::new(crate::QuickOpen), cx),
                        "rename" => this.start_rename(window, cx),
                        "theme" => window.dispatch_action(Box::new(crate::SelectTheme), cx),
                        "settings" => window.dispatch_action(Box::new(crate::OpenSettings), cx),
                        _ => {}
                    })
                })?;
            }
            // Zeit für Layout, Highlighting im Hintergrund und Dialog-Einblendung.
            for _ in 0..6 {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                cx.update_window(window, |_, window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                })?;
            }
            let image = cx.update_window(window, |_, window, _| window.render_to_image())??;
            image.save(&target)?;
            eprintln!(
                "screenshot {}x{} → {}",
                image.width(),
                image.height(),
                target.display()
            );
            anyhow::Ok(())
        }
        .await;
        if let Err(e) = result {
            eprintln!("screenshot fehlgeschlagen: {e:#}");
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}
