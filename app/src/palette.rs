//! Die zwei Suchen: `Cmd/Ctrl+K` (Befehle und Kürzel in einem) und
//! Quick Open (`Cmd/Ctrl+O`, Dateien).
//!
//! Beide nutzen die Befehlspalette von gpui-kit (`Command`) in einem
//! Rui-Dialog, filtern aber selbst: die Befehle nach Wörtern (auch
//! mehreren, auch nach Kürzeln), die Dateien unscharf (Fuzzy). Die `Cmd/Ctrl+K`-Suche ersetzt die Befehlspalette aus 0.6.x
//! (`Ctrl+Shift+P`) und den Kürzel-Spickzettel: eine Suche statt zwei.

use std::path::PathBuf;

use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _};
use gpui_kit::*;
use rui_core::quick_open::{self, FileEntry};

use crate::commands::{COMMANDS, Run};
use crate::view::Rui;
use crate::{QuickOpen, ShowSearch};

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
        let mut folders = vec![self.paths.notes_dir.clone()];
        if let Some(dir) = self.tab().path.as_ref().and_then(|p| p.parent()) {
            folders.push(dir.to_path_buf());
        }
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

/// Was die `Cmd/Ctrl+K`-Suche über einen Befehl durchsucht: Titel,
/// Stichwörter und Kürzel (`cmd-k` auch als `cmd k` und `cmd+k`).
fn haystack(command: &crate::commands::Command) -> String {
    let mut text = command.label.to_lowercase();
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
                .label(command.label)
                .child(move |_, cx| row(command.label.into(), keys(command), cx))
        });
        let query_owner = cx.weak_entity();
        let confirm_owner = cx.weak_entity();
        Command::new(&self.state)
            .items(items)
            .filterable(false)
            .placeholder("Befehl oder Kürzel suchen …")
            .bordered(false)
            .large()
            .max_h(px(420.))
            .empty(|_, _, cx| {
                div()
                    .p_3()
                    .text_color(cx.theme().muted_foreground)
                    .child("Kein passender Befehl")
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
            .placeholder("Datei suchen – Notizen und Ordner der offenen Datei")
            .bordered(false)
            .large()
            .max_h(px(420.))
            .empty(|_, _, cx| {
                div()
                    .p_3()
                    .text_color(cx.theme().muted_foreground)
                    .child("Keine passende Datei")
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
            .map(|i| COMMANDS[i].label)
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
