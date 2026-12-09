//! Pfad einer Datei kopieren und sie im Dateimanager zeigen: Klick auf den
//! Dateinamen in der Statusleiste, Rechtsklick dort oder auf einen Tab,
//! und zwei Einträge in der `Cmd/Ctrl+K`-Suche.

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::*;

use crate::i18n::t;
use crate::view::Rui;
use crate::{CopyPath, RevealInFileManager};

/// Name des Dateimanagers, wie ihn das System nennt.
pub(crate) fn reveal_label() -> &'static str {
    if cfg!(target_os = "macos") {
        t("Show in Finder", "Im Finder zeigen")
    } else if cfg!(windows) {
        t("Show in Explorer", "Im Explorer zeigen")
    } else {
        t("Show in file manager", "Im Dateimanager zeigen")
    }
}

/// Rechtsklick-Menü für einen Tab bzw. den Dateinamen in der Statusleiste.
/// `tab_items`: auch Umbenennen und Schliessen (nur oben am Tab).
pub(crate) fn menu(
    menu: PopupMenu,
    rui: WeakEntity<Rui>,
    id: u64,
    saved: bool,
    tab_items: bool,
) -> PopupMenu {
    let copy = rui.clone();
    let show = rui.clone();
    let menu = menu
        .item(
            PopupMenuItem::new(t("Copy path", "Pfad kopieren"))
                .disabled(!saved)
                .on_click(move |_, _, cx| {
                    let _ = copy.update(cx, |this, cx| this.copy_path(id, cx));
                }),
        )
        .item(
            PopupMenuItem::new(reveal_label())
                .disabled(!saved)
                .on_click(move |_, _, cx| {
                    let _ = show.update(cx, |this, cx| this.reveal(id, cx));
                }),
        );
    if !tab_items {
        return menu;
    }
    let rename = rui.clone();
    let close = rui;
    menu.separator()
        .item(
            PopupMenuItem::new(t("Rename", "Umbenennen")).on_click(move |_, window, cx| {
                let _ = rename.update(cx, |this, cx| {
                    if let Some(ix) = this.index_of(id) {
                        this.activate(ix, window, cx);
                        this.start_rename(window, cx);
                    }
                });
            }),
        )
        .item(
            PopupMenuItem::new(t("Close", "Schliessen")).on_click(move |_, window, cx| {
                let _ = close.update(cx, |this, cx| this.close_tab(id, window, cx));
            }),
        )
}

impl Rui {
    fn path_of(&self, id: u64) -> Option<std::path::PathBuf> {
        let ix = self.index_of(id)?;
        self.tabs[ix].path.clone()
    }

    /// Ganzen Pfad in die Zwischenablage, mit Meldung in der Statusleiste.
    pub(crate) fn copy_path(&mut self, id: u64, cx: &mut Context<Self>) {
        self.message = match self.path_of(id) {
            Some(path) => {
                let text = path.to_string_lossy().into_owned();
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                format!("{}: {text}", t("Path copied", "Pfad kopiert"))
            }
            None => t("Not saved yet – no path", "Noch nicht gespeichert – kein Pfad").into(),
        }
        .into();
        cx.notify();
    }

    /// Datei im Finder / Explorer / Dateimanager zeigen und markieren.
    pub(crate) fn reveal(&mut self, id: u64, cx: &mut Context<Self>) {
        match self.path_of(id) {
            Some(path) => cx.reveal_path(&path),
            None => {
                self.message =
                    t("Not saved yet – no path", "Noch nicht gespeichert – kein Pfad").into();
                cx.notify();
            }
        }
    }

    pub(crate) fn on_copy_path(&mut self, _: &CopyPath, _: &mut Window, cx: &mut Context<Self>) {
        let id = self.tab().id;
        self.copy_path(id, cx);
    }

    pub(crate) fn on_reveal(
        &mut self,
        _: &RevealInFileManager,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = self.tab().id;
        self.reveal(id, cx);
    }
}
