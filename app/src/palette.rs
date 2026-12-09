//! Die zwei Suchen: `Cmd/Ctrl+K` (Befehle und Kürzel in einem) und
//! Quick Open (`Cmd/Ctrl+O`, Dateien).
//!
//! Beide nutzen die Befehlspalette von gpui-kit (`Command`) in einem
//! Rui-Dialog, filtern aber selbst: die Befehle nach Wörtern (auch
//! mehreren, auch nach Kürzeln), die Dateien unscharf (Fuzzy). Die `Cmd/Ctrl+K`-Suche ersetzt die Befehlspalette aus 0.6.x
//! (`Ctrl+Shift+P`) und den Kürzel-Spickzettel: eine Suche statt zwei.

use std::path::PathBuf;

use gpui_kit::component::IndexPath;
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _};
use gpui_kit::*;
use rui_core::quick_open::{self, FileEntry};

use crate::commands::{COMMANDS, Run};
use crate::i18n::t;
use crate::view::Rui;
use crate::{QuickOpen, SelectTheme, ShowSearch};

/// So viele Treffer zeigt Quick Open höchstens.
const QUICK_OPEN_LIMIT: usize = 200;

/// Eine Zeile: links der Text, rechts leiser der Zusatz.
fn row(label: SharedString, detail: AnyElement, cx: &App) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .w_full()
        .min_w_0()
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(label),
        )
        .child(
            div()
                .flex_none()
                .max_w(relative(0.6))
                .overflow_hidden()
                .text_color(cx.theme().muted_foreground)
                .child(detail),
        )
}

/// Das Kürzel eines Befehls als Tasten-Zeichen (⌘K bzw. Ctrl+K).
fn keys(command: &'static crate::commands::Command) -> AnyElement {
    let Some(first) = command.keys().first() else {
        return div().into_any_element();
    };
    let Ok(stroke) = Keystroke::parse(first) else {
        return div().into_any_element();
    };
    let kbd = Kbd::new(stroke);
    if matches!(command.run, Run::Hint) && first.ends_with("-1") {
        // „Tab 1 bis 9“: ⌘1 … 9
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(kbd)
            .child("… 9")
            .into_any_element()
    } else {
        kbd.into_any_element()
    }
}

impl Rui {
    pub(crate) fn on_show_search(
        &mut self,
        _: &ShowSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        let rui = cx.entity().downgrade();
        let view = cx.new(|cx| SearchView::new(rui, window, cx));
        let focus = std::cell::Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if focus.replace(false) {
                let state = view.read(cx).state.clone();
                state.update(cx, |s, cx| s.focus(window, cx));
            }
            dialog
                .w(px(560.))
                .p_2()
                .child(div().debug_selector(|| "search".into()).child(view.clone()))
        });
    }

    /// Führt den Befehl aus der Tabelle aus: Fokus zurück in den Editor,
    /// dann die Aktion wie über ihr Tastenkürzel.
    pub(crate) fn run_command(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(command) = COMMANDS.get(ix) else {
            return;
        };
        let action = match command.run {
            Run::Rui(action, _) | Run::Editor(action) => action(),
            Run::Hint => return,
        };
        self.focus_active(window, cx);
        window.dispatch_action(action, cx);
    }

    pub(crate) fn on_quick_open(
        &mut self,
        _: &QuickOpen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        self.quick_open(None, window, cx);
    }

    /// Quick Open über Notizen-Ordner, Ordner der offenen Datei und den
    /// Ordner aus `rui ORDNER`. Mit `folder` (gerade `rui ORDNER`
    /// aufgerufen) nur über diesen Ordner, der ab dann dazugehört.
    pub(crate) fn quick_open(
        &mut self,
        folder: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folders = match folder {
            Some(folder) => {
                self.folder = Some(folder.clone());
                vec![folder]
            }
            None => {
                let mut folders = vec![self.paths.notes_dir.clone()];
                if let Some(dir) = self.tab().path.as_ref().and_then(|p| p.parent()) {
                    folders.push(dir.to_path_buf());
                }
                folders.extend(self.folder.clone());
                folders
            }
        };
        let rui = cx.entity().downgrade();
        let view = cx.new(|cx| QuickOpenView::new(folders, rui, window, cx));
        let focus = std::cell::Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if focus.replace(false) {
                let state = view.read(cx).state.clone();
                state.update(cx, |s, cx| s.focus(window, cx));
            }
            dialog.w(px(620.)).p_2().child(
                div()
                    .debug_selector(|| "quick-open".into())
                    .child(view.clone()),
            )
        });
    }
}

impl Rui {
    /// Theme-Auswahl: Jede markierte Zeile ist sofort zu sehen (Vorschau),
    /// Enter übernimmt, Escape oder ein Klick daneben stellt zurück.
    pub(crate) fn on_select_theme(
        &mut self,
        _: &SelectTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        let view = cx.new(|cx| ThemePicker::new(window, cx));
        let focus = std::cell::Cell::new(true);
        let on_close = view.downgrade();
        window.open_dialog(cx, move |dialog, window, cx| {
            if focus.replace(false) {
                let state = view.read(cx).state.clone();
                state.update(cx, |s, cx| s.focus(window, cx));
            }
            let on_close = on_close.clone();
            dialog
                .w(px(460.))
                .p_2()
                .on_close(move |_, _, cx| {
                    let _ = on_close.update(cx, |p, cx| p.revert(cx));
                })
                .child(
                    div()
                        .debug_selector(|| "theme-picker".into())
                        .child(view.clone()),
                )
        });
    }
}

/// Eine Zeile der Theme-Auswahl.
struct ThemeEntry {
    name: SharedString,
    detail: SharedString,
}

/// Theme-Auswahl mit Vorschau.
pub struct ThemePicker {
    pub(crate) state: Entity<CommandState>,
    entries: Vec<ThemeEntry>,
    hits: Vec<usize>,
    /// Das eingestellte Theme, zu dem Escape zurückkehrt.
    saved: String,
    confirmed: bool,
    /// Zeile des eingestellten Themes. Markiert wird sie erst nach dem
    /// ersten Zeichnen, vorher kennt die Liste ihre Zeilen noch nicht.
    preselect: Option<usize>,
}

impl ThemePicker {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let themes = cx.global::<crate::theme::Themes>();
        let entries: Vec<ThemeEntry> = themes
            .families
            .iter()
            .map(|f| {
                let detail = if f.name == rui_core::settings::OMARCHY_THEME {
                    t("follows Omarchy", "folgt Omarchy")
                } else {
                    match (f.light.is_some(), f.dark.is_some()) {
                        (true, true) => t("light + dark", "hell + dunkel"),
                        (true, false) => t("light only", "nur hell"),
                        _ => t("dark only", "nur dunkel"),
                    }
                };
                ThemeEntry {
                    name: f.name.clone().into(),
                    detail: detail.into(),
                }
            })
            .collect();
        let saved = crate::settings::get(cx).theme.clone();
        let current = entries.iter().position(|e| e.name.as_ref() == saved);
        let state = cx.new(|cx| CommandState::new(window, cx));
        Self {
            state,
            hits: (0..entries.len()).collect(),
            entries,
            saved,
            confirmed: false,
            preselect: current,
        }
    }

    /// Ohne Übernahme geschlossen: zurück zum eingestellten Theme.
    fn revert(&mut self, cx: &mut App) {
        if !self.confirmed {
            self.confirmed = true;
            crate::theme::show(&self.saved.clone(), cx);
        }
    }
}

impl Render for ThemePicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(row) = self.preselect.take() {
            let state = self.state.clone();
            window.defer(cx, move |window, cx| {
                state.update(cx, |s, cx| {
                    s.set_selected_index(Some(IndexPath::new(row)), window, cx)
                })
            });
        }
        let items = self.hits.iter().map(|&i| {
            let e = &self.entries[i];
            let (name, detail) = (e.name.clone(), e.detail.clone());
            CommandItem::new()
                .label(name.clone())
                .child(move |_, cx| row(name.clone(), detail.clone().into_any_element(), cx))
        });
        let query_owner = cx.weak_entity();
        let select_owner = cx.weak_entity();
        let confirm_owner = cx.weak_entity();
        let cancel_owner = cx.weak_entity();
        Command::new(&self.state)
            .items(items)
            .filterable(false)
            .placeholder(t("Choose a theme …", "Theme wählen …"))
            .bordered(false)
            .large()
            .max_h(px(420.))
            .on_query(move |query, _, cx| {
                let _ = query_owner.update(cx, |this, cx| {
                    let query = query.to_lowercase();
                    this.hits = (0..this.entries.len())
                        .filter(|&i| this.entries[i].name.to_lowercase().contains(&query))
                        .collect();
                    cx.notify();
                });
            })
            .on_select(move |index, _, cx| {
                let name = select_owner
                    .read_with(cx, |this, _| {
                        this.hits
                            .get(index.row)
                            .map(|&i| this.entries[i].name.to_string())
                    })
                    .ok()
                    .flatten();
                if let Some(name) = name {
                    crate::theme::show(&name, cx);
                }
            })
            .on_cancel(move |_, cx| {
                let _ = cancel_owner.update(cx, |this, cx| this.revert(cx));
            })
            .on_confirm(move |index, window, cx| {
                let name = confirm_owner
                    .update(cx, |this, _| {
                        let name = this
                            .hits
                            .get(index.row)
                            .map(|&i| this.entries[i].name.to_string());
                        if name.is_some() {
                            this.confirmed = true;
                        }
                        name
                    })
                    .ok()
                    .flatten();
                let Some(name) = name else {
                    return;
                };
                window.close_dialog(cx);
                if let Err(e) = crate::settings::update(cx, |s| s.theme = name.clone()) {
                    eprintln!("Einstellungen nicht gespeichert: {e}");
                }
                crate::theme::show(&name, cx);
            })
    }
}

/// Was die `Cmd/Ctrl+K`-Suche über einen Befehl durchsucht: Titel,
/// Stichwörter und Kürzel (`cmd-k` auch als `cmd k` und `cmd+k`).
fn haystack(command: &crate::commands::Command) -> String {
    let mut text = format!("{} {}", command.label.en, command.label.de).to_lowercase();
    for word in command.keywords {
        text.push(' ');
        text.push_str(&word.to_lowercase());
    }
    for key in command.mac.iter().chain(command.other) {
        text.push(' ');
        text.push_str(key);
        text.push(' ');
        text.push_str(&key.replace('-', "+"));
        text.push(' ');
        text.push_str(&key.replace('-', " "));
    }
    text
}

/// Die Befehle, in denen jedes Wort der Eingabe vorkommt, in der
/// Reihenfolge der Tabelle. „new tab“ findet „Neuer Tab“, „tab neu“ auch.
pub(crate) fn match_commands(query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    COMMANDS
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            let hay = haystack(c);
            words.iter().all(|w| hay.contains(w))
        })
        .map(|(i, _)| i)
        .collect()
}

/// `Cmd/Ctrl+K`: Befehle und Kürzel in einer Liste.
pub struct SearchView {
    pub(crate) state: Entity<CommandState>,
    hits: Vec<usize>,
    rui: WeakEntity<Rui>,
}

impl SearchView {
    fn new(rui: WeakEntity<Rui>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            state: cx.new(|cx| CommandState::new(window, cx)),
            hits: match_commands(""),
            rui,
        }
    }
}

impl Render for SearchView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.hits.iter().map(|&i| {
            let command = &COMMANDS[i];
            CommandItem::new()
                .label(command.label.get())
                .child(move |_, cx| row(command.label.get().into(), keys(command), cx))
        });
        let query_owner = cx.weak_entity();
        let confirm_owner = cx.weak_entity();
        Command::new(&self.state)
            .items(items)
            .filterable(false)
            .placeholder(t(
                "Search commands and shortcuts …",
                "Befehl oder Kürzel suchen …",
            ))
            .bordered(false)
            .large()
            .max_h(px(420.))
            .empty(|_, _, cx| {
                div()
                    .p_3()
                    .text_color(cx.theme().muted_foreground)
                    .child(t("No matching command", "Kein passender Befehl"))
            })
            .on_query(move |query, _, cx| {
                let _ = query_owner.update(cx, |this, cx| {
                    this.hits = match_commands(query);
                    cx.notify();
                });
            })
            .on_confirm(move |index, window, cx| {
                let Some((ix, rui)) = confirm_owner
                    .read_with(cx, |this, _| {
                        this.hits.get(index.row).map(|&ix| (ix, this.rui.clone()))
                    })
                    .ok()
                    .flatten()
                else {
                    return;
                };
                window.close_dialog(cx);
                let _ = rui.update(cx, |this, cx| this.run_command(ix, window, cx));
            })
    }
}

/// Quick Open: liest die Ordner im Hintergrund, filtert bei jedem
/// Tastendruck mit der Fuzzy-Suche aus `rui-core`.
pub struct QuickOpenView {
    pub(crate) state: Entity<CommandState>,
    files: Vec<FileEntry>,
    hits: Vec<usize>,
    rui: WeakEntity<Rui>,
}

impl QuickOpenView {
    fn new(
        folders: Vec<PathBuf>,
        rui: WeakEntity<Rui>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = cx.new(|cx| {
            let mut s = CommandState::new(window, cx);
            s.set_loading(true, window, cx);
            s
        });
        let scan = cx.background_spawn(async move { quick_open::scan(&folders) });
        cx.spawn_in(window, async move |this, cx| {
            let files = scan.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.files = files;
                let query = this.state.read(cx).query(cx).to_string();
                this.hits = quick_open::rank(&query, &this.files, QUICK_OPEN_LIMIT);
                this.state
                    .update(cx, |s, cx| s.set_loading(false, window, cx));
                cx.notify();
            });
        })
        .detach();
        Self {
            state,
            files: Vec::new(),
            hits: Vec::new(),
            rui,
        }
    }
}

impl Render for QuickOpenView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.hits.iter().map(|&i| {
            let file = &self.files[i];
            let name: SharedString = file.name.clone().into();
            let folder: SharedString = std::path::Path::new(&file.relative)
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
                .into();
            let label = name.clone();
            CommandItem::new()
                .label(name)
                .child(move |_, cx| row(label.clone(), folder.clone().into_any_element(), cx))
        });
        let query_owner = cx.weak_entity();
        let confirm_owner = cx.weak_entity();
        Command::new(&self.state)
            .items(items)
            .filterable(false)
            .placeholder(t(
                "Find a file – notes and the folder of the open file",
                "Datei suchen – Notizen und Ordner der offenen Datei",
            ))
            .bordered(false)
            .large()
            .max_h(px(420.))
            .empty(|_, _, cx| {
                div()
                    .p_3()
                    .text_color(cx.theme().muted_foreground)
                    .child(t("No matching file", "Keine passende Datei"))
            })
            .on_query(move |query, _, cx| {
                let _ = query_owner.update(cx, |this, cx| {
                    this.hits = quick_open::rank(query, &this.files, QUICK_OPEN_LIMIT);
                    cx.notify();
                });
            })
            .on_confirm(move |index, window, cx| {
                let Some((path, rui)) = confirm_owner
                    .read_with(cx, |this, _| {
                        let path = this
                            .hits
                            .get(index.row)
                            .map(|&i| this.files[i].path.clone());
                        path.map(|p| (p, this.rui.clone()))
                    })
                    .ok()
                    .flatten()
                else {
                    return;
                };
                window.close_dialog(cx);
                let _ = rui.update(cx, |this, cx| this.open_path(path, window, cx));
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{COMMANDS, match_commands};

    fn labels(query: &str) -> Vec<&'static str> {
        match_commands(query)
            .into_iter()
            .map(|i| COMMANDS[i].label.de)
            .collect()
    }

    #[test]
    fn suche_nach_woertern_und_kuerzeln() {
        assert_eq!(labels("").len(), COMMANDS.len());
        assert!(labels("new tab").contains(&"Neuer Tab"));
        assert!(labels("tab neu").contains(&"Neuer Tab"));
        assert_eq!(labels("umbruch"), ["Zeilenumbruch an/aus"]);
        // Kürzel: so, wie man sie schreibt.
        assert!(labels("f2").contains(&"Tab umbenennen"));
        assert!(labels("ctrl+tab").contains(&"Nächster Tab"));
        assert!(labels("xyz").is_empty());
    }
}
