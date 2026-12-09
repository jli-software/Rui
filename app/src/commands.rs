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

use crate::i18n::Text;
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
    pub label: Text,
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
        label: Text {
            en: "New tab",
            de: "Neuer Tab",
        },
        keywords: &["new", "tab", "datei", "file", "notiz", "note"],
        mac: &["cmd-n", "cmd-t"],
        other: &["ctrl-n", "ctrl-t"],
        run: rui!(NewFile),
    },
    Command {
        label: Text {
            en: "Quick open …",
            de: "Schnell öffnen …",
        },
        keywords: &["quick open", "datei", "file", "suchen", "fuzzy", "notizen"],
        mac: &["cmd-o"],
        other: &["ctrl-o"],
        run: rui!(QuickOpen),
    },
    Command {
        label: Text {
            en: "Open … (system dialog)",
            de: "Öffnen … (Systemdialog)",
        },
        keywords: &["open", "datei", "file", "ordner"],
        mac: &["cmd-shift-o"],
        other: &["ctrl-shift-o"],
        run: rui!(OpenFile),
    },
    Command {
        label: Text {
            en: "Save",
            de: "Speichern",
        },
        keywords: &["save", "sichern"],
        mac: &["cmd-s"],
        other: &["ctrl-s"],
        run: rui!(Save),
    },
    Command {
        label: Text {
            en: "Save as …",
            de: "Speichern unter …",
        },
        keywords: &["save as", "kopie", "copy"],
        mac: &["cmd-shift-s"],
        other: &["ctrl-shift-s"],
        run: rui!(SaveAs),
    },
    Command {
        label: Text {
            en: "Rename tab",
            de: "Tab umbenennen",
        },
        keywords: &["rename", "name", "datei", "file"],
        mac: &["f2"],
        other: &["f2"],
        run: rui!(RenameTab),
    },
    Command {
        label: Text {
            en: "Close tab",
            de: "Tab schliessen",
        },
        keywords: &["close", "zu"],
        mac: &["cmd-w"],
        other: &["ctrl-w"],
        run: rui!(CloseTab),
    },
    Command {
        label: Text {
            en: "Next tab",
            de: "Nächster Tab",
        },
        keywords: &["next", "tab", "wechseln", "switch"],
        mac: &["ctrl-tab", "cmd-alt-right"],
        other: &["ctrl-tab", "ctrl-pagedown"],
        run: rui!(NextTab),
    },
    Command {
        label: Text {
            en: "Previous tab",
            de: "Vorheriger Tab",
        },
        keywords: &["previous", "prev", "tab", "wechseln", "switch"],
        mac: &["ctrl-shift-tab", "cmd-alt-left"],
        other: &["ctrl-shift-tab", "ctrl-pageup"],
        run: rui!(PrevTab),
    },
    Command {
        label: Text {
            en: "Tab 1 to 9 directly (9 = last)",
            de: "Tab 1 bis 9 direkt (9 = letzter)",
        },
        keywords: &["tab", "nummer", "number", "springen"],
        mac: &["cmd-1"],
        other: &["ctrl-1"],
        run: Run::Hint,
    },
    Command {
        label: Text {
            en: "Go to line …",
            de: "Gehe zu Zeile …",
        },
        keywords: &["go to line", "goto", "zeile", "line", "springen"],
        mac: &["cmd-g"],
        other: &["ctrl-g"],
        run: rui!(GoToLine),
    },
    Command {
        label: Text {
            en: "Find",
            de: "Suchen",
        },
        keywords: &["find", "search", "finden"],
        mac: &["cmd-f"],
        other: &["ctrl-f"],
        run: ed!(editor::Search),
    },
    Command {
        label: Text {
            en: "Find and replace",
            de: "Suchen und ersetzen",
        },
        keywords: &["replace", "ersetzen"],
        mac: &["cmd-shift-f"],
        other: &["ctrl-h"],
        run: ed!(editor::Replace),
    },
    Command {
        label: Text {
            en: "Word wrap on/off",
            de: "Zeilenumbruch an/aus",
        },
        keywords: &["wrap", "umbruch", "soft wrap", "zeilen"],
        // Mac: Ctrl+Z (Rückgängig ist Cmd+Z, ⌥Z tippt ein Zeichen).
        mac: &["ctrl-z"],
        other: &["alt-z"],
        run: rui!(ToggleWrap),
    },
    Command {
        label: Text {
            en: "Choose theme …",
            de: "Theme wählen …",
        },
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
        label: Text {
            en: "Settings …",
            de: "Einstellungen …",
        },
        keywords: &[
            "settings",
            "preferences",
            "optionen",
            "konfiguration",
            "schrift",
            "font",
            "sprache",
            "language",
            "notizen",
        ],
        mac: &["cmd-i", "cmd-,"],
        other: &["ctrl-i", "ctrl-,"],
        run: rui!(OpenSettings),
    },
    Command {
        label: Text {
            en: "Copy path of this file",
            de: "Pfad dieser Datei kopieren",
        },
        keywords: &["path", "pfad", "clipboard", "zwischenablage", "kopieren", "copy"],
        mac: &[],
        other: &[],
        run: rui!(CopyPath),
    },
    Command {
        label: Text {
            en: "Show file in Finder / Explorer",
            de: "Datei im Finder / Explorer zeigen",
        },
        keywords: &[
            "reveal", "finder", "explorer", "dateimanager", "file manager", "ordner", "folder",
            "zeigen", "show",
        ],
        mac: &[],
        other: &[],
        run: rui!(RevealInFileManager),
    },
    Command {
        label: Text {
            en: "Install terminal command `rui`",
            de: "Terminal-Befehl `rui` einrichten",
        },
        keywords: &["terminal", "shell", "cli", "path", "befehl", "command", "kommandozeile"],
        mac: &[],
        other: &[],
        run: rui!(InstallCli),
    },
    Command {
        label: Text {
            en: "Remove terminal command `rui`",
            de: "Terminal-Befehl `rui` entfernen",
        },
        keywords: &["terminal", "shell", "cli", "path", "befehl", "command", "uninstall"],
        mac: &[],
        other: &[],
        run: rui!(UninstallCli),
    },
    Command {
        label: Text {
            en: "Make Rui the default app for text files …",
            de: "Rui als Standard-Programm für Textdateien …",
        },
        keywords: &[
            "default", "standard", "öffnen mit", "open with", "dateitypen", "file types",
            "zuordnung", "association", "ps1", "txt", "md",
        ],
        mac: &[],
        other: &[],
        run: rui!(DefaultApp),
    },
    Command {
        label: Text {
            en: "Undo",
            de: "Rückgängig",
        },
        keywords: &["undo"],
        mac: &["cmd-z"],
        other: &["ctrl-z"],
        run: ed!(editor::Undo),
    },
    Command {
        label: Text {
            en: "Redo",
            de: "Wiederholen",
        },
        keywords: &["redo"],
        mac: &["cmd-shift-z"],
        other: &["ctrl-y"],
        run: ed!(editor::Redo),
    },
    Command {
        label: Text {
            en: "Select all",
            de: "Alles markieren",
        },
        keywords: &["select all", "auswahl"],
        mac: &["cmd-a"],
        other: &["ctrl-a"],
        run: ed!(editor::SelectAll),
    },
    Command {
        label: Text {
            en: "Copy",
            de: "Kopieren",
        },
        keywords: &["copy", "zwischenablage", "clipboard"],
        mac: &["cmd-c"],
        other: &["ctrl-c"],
        run: ed!(editor::Copy),
    },
    Command {
        label: Text {
            en: "Cut",
            de: "Ausschneiden",
        },
        keywords: &["cut", "zwischenablage", "clipboard"],
        mac: &["cmd-x"],
        other: &["ctrl-x"],
        run: ed!(editor::Cut),
    },
    Command {
        label: Text {
            en: "Paste",
            de: "Einfügen",
        },
        keywords: &["paste", "zwischenablage", "clipboard"],
        mac: &["cmd-v"],
        other: &["ctrl-v"],
        run: ed!(editor::Paste),
    },
    Command {
        label: Text {
            en: "Search commands and shortcuts",
            de: "Befehle und Kürzel suchen",
        },
        keywords: &["command", "palette", "shortcuts", "kürzel", "hilfe", "help"],
        mac: &["cmd-k"],
        other: &["ctrl-k"],
        run: rui!(ShowSearch),
    },
    Command {
        label: Text {
            en: "Quit",
            de: "Beenden",
        },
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
