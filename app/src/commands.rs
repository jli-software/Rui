//! Alle Befehle mit ihren Tastenkürzeln – eine Tabelle für beides.
//!
//! Aus ihr entstehen die Tastenbelegung (`bind_keys`) und die Liste der
//! `Cmd/Ctrl+K`-Suche. So kann ein Kürzel nicht in der Suche anders stehen,
//! als es tatsächlich belegt ist.
//!
//! Auf dem Mac mit Cmd, sonst mit Ctrl. Keine Alt+Buchstabe-Kürzel: Auf der
//! Schweizer Mac-Tastatur sind das Zeichen (⌥G = @).

use gpui_kit::component::input as editor;
use gpui_kit::*;

use crate::*;

/// Wer einen Befehl ausführt.
pub enum Run {
    /// Eine Rui-Aktion (Kontext `Rui`): die Aktion und ihre Tastenbelegung.
    Rui(fn() -> Box<dyn Action>, fn(&'static str) -> KeyBinding),
    /// Eine Aktion des Editors (Suchen, Rückgängig …): Rui gibt dem Editor
    /// den Fokus und reicht sie weiter.
    Editor(fn() -> Box<dyn Action>),
    /// Nur ein Hinweis in der Suche, z. B. `Cmd/Ctrl+1 … 9`.
    Hint,
}

pub struct Command {
    pub label: &'static str,
    /// Weitere Suchbegriffe, auch englisch.
    pub keywords: &'static [&'static str],
    /// Kürzel auf dem Mac und auf Windows/Linux. Das erste wird angezeigt.
    pub mac: &'static [&'static str],
    pub other: &'static [&'static str],
    pub run: Run,
}

impl Command {
    pub fn keys(&self) -> &'static [&'static str] {
        if cfg!(target_os = "macos") {
            self.mac
        } else {
            self.other
        }
    }
}

macro_rules! rui {
    ($a:expr) => {
        Run::Rui(|| Box::new($a), |key| KeyBinding::new(key, $a, Some("Rui")))
    };
}
macro_rules! ed {
    ($a:expr) => {
        Run::Editor(|| Box::new($a))
    };
}

pub static COMMANDS: &[Command] = &[
    Command {
        label: "Neuer Tab",
        keywords: &["new", "tab", "datei", "file", "notiz", "note"],
        mac: &["cmd-n", "cmd-t"],
        other: &["ctrl-n", "ctrl-t"],
        run: rui!(NewFile),
    },
    Command {
        label: "Schnell öffnen …",
        keywords: &["quick open", "datei", "file", "suchen", "fuzzy", "notizen"],
        mac: &["cmd-o"],
        other: &["ctrl-o"],
        run: rui!(QuickOpen),
    },
    Command {
        label: "Öffnen … (Systemdialog)",
        keywords: &["open", "datei", "file", "ordner"],
        mac: &["cmd-shift-o"],
        other: &["ctrl-shift-o"],
        run: rui!(OpenFile),
    },
    Command {
        label: "Speichern",
        keywords: &["save", "sichern"],
        mac: &["cmd-s"],
        other: &["ctrl-s"],
        run: rui!(Save),
    },
    Command {
        label: "Speichern unter …",
        keywords: &["save as", "kopie", "copy"],
        mac: &["cmd-shift-s"],
        other: &["ctrl-shift-s"],
        run: rui!(SaveAs),
    },
    Command {
        label: "Tab umbenennen",
        keywords: &["rename", "name", "datei", "file"],
        mac: &["f2"],
        other: &["f2"],
        run: rui!(RenameTab),
    },
    Command {
        label: "Tab schliessen",
        keywords: &["close", "zu"],
        mac: &["cmd-w"],
        other: &["ctrl-w"],
        run: rui!(CloseTab),
    },
    Command {
        label: "Nächster Tab",
        keywords: &["next", "tab", "wechseln", "switch"],
        mac: &["ctrl-tab", "cmd-alt-right"],
        other: &["ctrl-tab", "ctrl-pagedown"],
        run: rui!(NextTab),
    },
    Command {
        label: "Vorheriger Tab",
        keywords: &["previous", "prev", "tab", "wechseln", "switch"],
        mac: &["ctrl-shift-tab", "cmd-alt-left"],
        other: &["ctrl-shift-tab", "ctrl-pageup"],
        run: rui!(PrevTab),
    },
    Command {
        label: "Tab 1 bis 9 direkt (9 = letzter)",
        keywords: &["tab", "nummer", "number", "springen"],
        mac: &["cmd-1"],
        other: &["ctrl-1"],
        run: Run::Hint,
    },
    Command {
        label: "Gehe zu Zeile …",
        keywords: &["go to line", "goto", "zeile", "line", "springen"],
        mac: &["cmd-g"],
        other: &["ctrl-g"],
        run: rui!(GoToLine),
    },
    Command {
        label: "Suchen",
        keywords: &["find", "search", "finden"],
        mac: &["cmd-f"],
        other: &["ctrl-f"],
        run: ed!(editor::Search),
    },
    Command {
        label: "Suchen und ersetzen",
        keywords: &["replace", "ersetzen"],
        mac: &["cmd-shift-f"],
        other: &["ctrl-h"],
        run: ed!(editor::Replace),
    },
    Command {
        label: "Zeilenumbruch an/aus",
        keywords: &["wrap", "umbruch", "soft wrap", "zeilen"],
        // Mac: Ctrl+Z (Rückgängig ist Cmd+Z, ⌥Z tippt ein Zeichen).
        mac: &["ctrl-z"],
        other: &["alt-z"],
        run: rui!(ToggleWrap),
    },
    Command {
        label: "Theme wählen …",
        keywords: &[
            "theme",
            "farben",
            "colors",
            "farbschema",
            "dark",
            "light",
            "hell",
            "dunkel",
            "aussehen",
            "appearance",
        ],
        mac: &[],
        other: &[],
        run: rui!(SelectTheme),
    },
    Command {
        label: "Rückgängig",
        keywords: &["undo"],
        mac: &["cmd-z"],
        other: &["ctrl-z"],
        run: ed!(editor::Undo),
    },
    Command {
        label: "Wiederholen",
        keywords: &["redo"],
        mac: &["cmd-shift-z"],
        other: &["ctrl-y"],
        run: ed!(editor::Redo),
    },
    Command {
        label: "Alles markieren",
        keywords: &["select all", "auswahl"],
        mac: &["cmd-a"],
        other: &["ctrl-a"],
        run: ed!(editor::SelectAll),
    },
    Command {
        label: "Kopieren",
        keywords: &["copy", "zwischenablage", "clipboard"],
        mac: &["cmd-c"],
        other: &["ctrl-c"],
        run: ed!(editor::Copy),
    },
    Command {
        label: "Ausschneiden",
        keywords: &["cut", "zwischenablage", "clipboard"],
        mac: &["cmd-x"],
        other: &["ctrl-x"],
        run: ed!(editor::Cut),
    },
    Command {
        label: "Einfügen",
        keywords: &["paste", "zwischenablage", "clipboard"],
        mac: &["cmd-v"],
        other: &["ctrl-v"],
        run: ed!(editor::Paste),
    },
    Command {
        label: "Befehle und Kürzel suchen",
        keywords: &["command", "palette", "shortcuts", "kürzel", "hilfe", "help"],
        mac: &["cmd-k"],
        other: &["ctrl-k"],
        run: rui!(ShowSearch),
    },
    Command {
        label: "Beenden",
        keywords: &["quit", "exit", "schliessen"],
        mac: &["cmd-q"],
        other: &["ctrl-q"],
        run: rui!(Quit),
    },
];

/// Belegt alle Kürzel aus der Tabelle (Editor-Kürzel bringt gpui-kit mit),
/// dazu `Cmd/Ctrl+1 … 9`.
pub fn bind_keys(cx: &mut App) {
    const MAC: [&str; 9] = [
        "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9",
    ];
    const OTHER: [&str; 9] = [
        "ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4", "ctrl-5", "ctrl-6", "ctrl-7", "ctrl-8", "ctrl-9",
    ];
    let numbers = if cfg!(target_os = "macos") {
        MAC
    } else {
        OTHER
    };
    let mut bindings = Vec::new();
    for command in COMMANDS {
        if let Run::Rui(_, bind) = command.run {
            bindings.extend(command.keys().iter().map(|key| bind(key)));
        }
    }
    for (n, key) in numbers.into_iter().enumerate() {
        bindings.push(KeyBinding::new(key, ActivateTab(n + 1), Some("Rui")));
    }
    cx.bind_keys(bindings);
}
