//! Tabs, „immer gespeichert“ und die Sitzung.
//!
//! Die Regel, die Rui einhält: **Es geht nichts verloren.**
//!
//! - Namenlose Tabs und Dateien im Notizen-Ordner sind **Notizen**: Sie
//!   speichern sich nach einer kurzen Tipp-Pause selbst. Ein namenloser Tab
//!   landet dabei als `2026-12-09 1423.md` im Notizen-Ordner.
//! - Andere Dateien speichert nur `Cmd/Ctrl+S` (wie in 0.6.x: Wer ein
//!   Profil nur nachschlägt, darf es nicht durch einen verirrten
//!   Tastendruck verändern). Ihre ungespeicherten Änderungen überleben aber
//!   jeden Neustart: Sie stehen in der Sitzung.
//! - Die Sitzung (`session.json`) hält alle Tabs, Cursor und
//!   Ungespeichertes. Beim Start ist offen, was zuletzt offen war.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::component::input::{
    EditorState, InputEvent, InputState, Position, RopeExt as _, TabSize,
};
use gpui_kit::*;
use rui_core::document::{self, Document, SavePrecondition};
use rui_core::language;
use rui_core::session::{Session, TabSession};

use crate::i18n::t;
use crate::view::{Renaming, Rui, Tab, WRAP_LIMIT_BYTES};
use crate::{ActivateTab, CloseTab, NextTab, PrevTab, RenameTab};

/// Tipp-Pause, nach der sich eine Notiz selbst speichert.
pub const AUTOSAVE_DELAY: Duration = Duration::from_millis(600);
/// Die Sitzung ist ein Sicherheitsnetz, keine Datenbank: gedrosselt.
pub const SESSION_DELAY: Duration = Duration::from_millis(1500);

fn now_ms() -> i64 {
    crate::epoch_ms() as i64
}

/// Was ein neuer Tab mitbringt.
struct TabInit {
    path: Option<PathBuf>,
    doc: Option<Document>,
    content: String,
    dirty: bool,
    created_at_ms: i64,
    cursor: usize,
}

/// Liest eine Datei über `rui-core`; den Text nicht doppelt halten.
fn read(path: &Path) -> Result<(Document, String), String> {
    let mut doc = document::open_file(path.to_string_lossy().into(), true)?;
    let content = std::mem::take(&mut doc.content);
    Ok((doc, content))
}

/// Byte-Offset → Zeile/Spalte (Spalte in Zeichen) für `set_cursor_position`.
fn offset_to_position(text: &str, offset: usize) -> Position {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &text[..offset];
    let line = before.matches('\n').count();
    let col = before.rsplit('\n').next().unwrap_or("").chars().count();
    Position::new(line as u32, col as u32)
}

impl Rui {
    // ---- Tabs anlegen und wechseln -----------------------------------------

    fn make_tab(&mut self, init: TabInit, window: &mut Window, cx: &mut Context<Self>) -> Tab {
        let id = self.next_id;
        self.next_id += 1;
        let language = language::detect(
            init.path.as_deref(),
            init.content.lines().next().unwrap_or(""),
        );
        let prefs = crate::settings::get(cx);
        let wrap = prefs.word_wrap && init.content.len() <= WRAP_LIMIT_BYTES;
        let (line_numbers, tab_size) = (prefs.line_numbers, tab_size(prefs));
        let cursor = (init.cursor > 0).then(|| offset_to_position(&init.content, init.cursor));
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(language.id)
                .line_number(line_numbers)
                .tab_size(tab_size)
                .folding(false)
                .searchable(true)
                .soft_wrap(wrap)
                .default_value(init.content)
        });
        if let Some(pos) = cursor {
            editor.update(cx, |s, cx| s.set_cursor_position(pos, window, cx));
        }
        let changes = cx.subscribe(
            &editor,
            move |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.on_change(id, cx);
                }
                cx.notify();
            },
        );
        Tab {
            id,
            editor,
            path: init.path,
            doc: init.doc,
            language,
            dirty: init.dirty,
            wrap,
            created_at_ms: init.created_at_ms,
            autosave: None,
            _changes: changes,
        }
    }

    /// Ein leerer, namenloser Tab, der noch nichts enthält.
    pub(crate) fn is_blank(&self, ix: usize, cx: &App) -> bool {
        let tab = &self.tabs[ix];
        tab.path.is_none() && !tab.dirty && tab.editor.read(cx).text().len() == 0
    }

    /// Neuer leerer Tab am Ende, aktiv.
    pub(crate) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.make_tab(
            TabInit {
                path: None,
                doc: None,
                content: String::new(),
                dirty: false,
                created_at_ms: now_ms(),
                cursor: 0,
            },
            window,
            cx,
        );
        self.tabs.push(tab);
        self.activate(self.tabs.len() - 1, window, cx);
    }

    /// Öffnet `path` in einem Tab. Ist die Datei schon offen, springt Rui zu
    /// ihrem Tab. Ein leerer namenloser Tab wird dabei ersetzt.
    pub(crate) fn open_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = self.tabs.iter().position(|t| {
            t.path
                .as_deref()
                .is_some_and(|p| document::same_file(p, &path))
        }) {
            self.activate(ix, window, cx);
            return;
        }
        let (doc, content) = if path.exists() {
            match read(&path) {
                Ok((doc, content)) => (Some(doc), content),
                Err(e) => {
                    self.message = crate::i18n::error(e).into();
                    cx.notify();
                    return;
                }
            }
        } else {
            // `rui neu.md`: Die Datei entsteht beim ersten Speichern.
            (None, String::new())
        };
        let replace =
            (!self.tabs.is_empty() && self.is_blank(self.active, cx)).then_some(self.active);
        let tab = self.make_tab(
            TabInit {
                path: Some(path),
                doc,
                content,
                dirty: false,
                created_at_ms: now_ms(),
                cursor: 0,
            },
            window,
            cx,
        );
        match replace {
            Some(ix) => self.tabs[ix] = tab,
            None => self.tabs.push(tab),
        }
        let ix = replace.unwrap_or(self.tabs.len() - 1);
        self.message = SharedString::default();
        self.activate(ix, window, cx);
    }

    pub(crate) fn activate(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        if self
            .renaming
            .as_ref()
            .is_some_and(|r| Some(r.tab) != self.tabs.get(ix).map(|t| t.id))
        {
            self.renaming = None;
        }
        self.active = ix;
        self.focus_active(window, cx);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub(crate) fn on_next_tab(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        let ix = (self.active + 1) % self.tabs.len();
        self.activate(ix, window, cx);
    }

    pub(crate) fn on_prev_tab(&mut self, _: &PrevTab, window: &mut Window, cx: &mut Context<Self>) {
        let ix = (self.active + self.tabs.len() - 1) % self.tabs.len();
        self.activate(ix, window, cx);
    }

    /// `Cmd/Ctrl+1 … 9`; die 9 springt ans Ende wie im Browser.
    pub(crate) fn on_activate_tab(
        &mut self,
        action: &ActivateTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ix = if action.0 >= 9 {
            self.tabs.len() - 1
        } else {
            action.0.saturating_sub(1)
        };
        self.activate(ix, window, cx);
    }

    // ---- Schliessen --------------------------------------------------------

    pub(crate) fn on_close_tab(
        &mut self,
        _: &CloseTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = self.tab().id;
        self.close_tab(id, window, cx);
    }

    /// Schliesst einen Tab. Notizen werden vorher gespeichert; eine andere
    /// Datei mit ungespeicherten Änderungen fragt zuerst.
    pub(crate) fn close_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.index_of(id) else {
            return;
        };
        if self.saves_itself(ix)
            && self.tabs[ix].dirty
            && let Err(e) = self.autosave_now(id, cx)
        {
            self.message = crate::i18n::error(e).into();
        }
        if self.tabs[ix].dirty {
            self.activate(ix, window, cx);
            self.ask_unsaved(crate::files::After::Close(id), window, cx);
        } else {
            self.remove_tab(id, window, cx);
        }
    }

    /// Entfernt den Tab ohne Rückfrage. Der letzte Tab wird durch einen
    /// leeren ersetzt: Ein Fenster ohne Tab gibt es nicht.
    pub(crate) fn remove_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.index_of(id) else {
            return;
        };
        if self.renaming.as_ref().is_some_and(|r| r.tab == id) {
            self.renaming = None;
        }
        self.tabs.remove(ix);
        if self.tabs.is_empty() {
            self.new_tab(window, cx);
            return;
        }
        let active = if ix < self.active || self.active >= self.tabs.len() {
            self.active.saturating_sub(1)
        } else {
            self.active
        };
        self.activate(active, window, cx);
    }

    // ---- Immer gespeichert -------------------------------------------------

    /// Ob ein Tab sich selbst speichert: namenlos oder im Notizen-Ordner.
    pub(crate) fn saves_itself(&self, ix: usize) -> bool {
        match &self.tabs[ix].path {
            None => true,
            Some(p) => self.paths.is_note(p),
        }
    }

    fn on_change(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(ix) = self.index_of(id) else {
            return;
        };
        self.tabs[ix].dirty = true;
        if self.saves_itself(ix) {
            let task = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(AUTOSAVE_DELAY).await;
                let _ = this.update(cx, |this, cx| {
                    if let Err(e) = this.autosave_now(id, cx) {
                        this.message = crate::i18n::error(e).into();
                    }
                    cx.notify();
                });
            });
            self.tabs[ix].autosave = Some(task);
        }
        self.schedule_session_save(cx);
    }

    /// Speichert eine Notiz sofort. Ein leerer namenloser Tab bleibt
    /// ungespeichert: Er soll keine leeren Dateien hinterlassen.
    pub(crate) fn autosave_now(&mut self, id: u64, cx: &mut Context<Self>) -> Result<(), String> {
        let Some(ix) = self.index_of(id) else {
            return Ok(());
        };
        self.tabs[ix].autosave = None;
        if !self.tabs[ix].dirty || !self.saves_itself(ix) {
            return Ok(());
        }
        let tab = &mut self.tabs[ix];
        match tab.path.clone() {
            Some(path) => write_tab(tab, &path, cx)?,
            None => {
                let content = tab.editor.read(cx).text().to_string();
                if content.trim().is_empty() {
                    return Ok(());
                }
                let line_ending = document::LineEnding::platform_default();
                let extension = crate::settings::get(cx).note_extension.as_str();
                let placed = document::save_note(
                    &self.paths.notes_dir,
                    extension,
                    content,
                    "UTF-8",
                    false,
                    line_ending,
                    tab.created_at_ms,
                )?;
                set_saved(
                    tab,
                    placed.path,
                    placed.version,
                    "UTF-8",
                    false,
                    line_ending,
                );
                redetect(tab, cx);
            }
        }
        self.schedule_session_save(cx);
        cx.notify();
        Ok(())
    }

    // ---- Umbenennen --------------------------------------------------------

    pub(crate) fn on_rename_tab(
        &mut self,
        _: &RenameTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_rename(window, cx);
    }

    /// Feld im aktiven Tab: Enter benennt die Datei auf der Platte um,
    /// Escape oder Wegklicken bricht ab.
    pub(crate) fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tab();
        let id = tab.id;
        let name = tab
            .path
            .as_ref()
            .map(|_| tab.file_name())
            .unwrap_or_default();
        // Nur den Namen ohne Endung markieren: Meist ändert man den.
        let stem = name.rfind('.').filter(|&i| i > 0).unwrap_or(name.len());
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx)
                .placeholder(t("Name, e.g. note.md", "Name, z. B. notiz.md"))
                .default_value(name.clone());
            state.set_selected_range(0..stem, cx);
            state
        });
        let events =
            cx.subscribe_in(
                &input,
                window,
                move |this, input, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => {
                        let name = input.read(cx).value().to_string();
                        this.commit_rename(id, &name, window, cx);
                    }
                    InputEvent::Blur if this.renaming.as_ref().is_some_and(|r| r.tab == id) => {
                        this.renaming = None;
                        cx.notify();
                    }
                    _ => {}
                },
            );
        input.update(cx, |s, cx| s.focus(window, cx));
        self.renaming = Some(Renaming {
            tab: id,
            input,
            _events: events,
        });
        cx.notify();
    }

    pub(crate) fn cancel_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.renaming.take().is_some() {
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn commit_rename(
        &mut self,
        id: u64,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = self.rename(id, name, cx);
        match result {
            Ok(()) => {
                self.renaming = None;
                self.focus_active(window, cx);
                self.schedule_session_save(cx);
            }
            // Das Feld bleibt offen, damit man den Namen korrigieren kann.
            Err(e) => self.message = crate::i18n::error(e).into(),
        }
        cx.notify();
    }

    fn rename(&mut self, id: u64, name: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let ix = self.index_of(id).ok_or(t("Tab is gone", "Tab ist weg"))?;
        if self.saves_itself(ix) && self.tabs[ix].path.is_some() {
            // Erst den letzten Stand der Notiz sichern, dann umbenennen.
            self.autosave_now(id, cx)?;
        }
        let notes_dir = self.paths.notes_dir.clone();
        let tab = &mut self.tabs[ix];
        match (tab.path.clone(), tab.doc.as_ref()) {
            (Some(path), Some(doc)) => {
                let placed = document::rename_file(&path, name, &doc.version).map_err(|e| {
                    if e == "FILE_CHANGED" {
                        t(
                            "Not renamed: the file was changed outside Rui",
                            "Nicht umbenannt: Die Datei wurde von aussen geändert",
                        )
                        .to_string()
                    } else {
                        e
                    }
                })?;
                if let Some(doc) = tab.doc.as_mut() {
                    doc.path = Some(placed.path.to_string_lossy().into());
                }
                tab.path = Some(placed.path);
            }
            (Some(_), None) => {
                return Err(t("Save first, then rename", "Erst speichern, dann umbenennen").into());
            }
            (None, _) => {
                // Namenlos: Mit dem Namen bekommt der Tab seinen Ort im
                // Notizen-Ordner – derselbe, den er ohnehin bekäme.
                let content = tab.editor.read(cx).text().to_string();
                let line_ending = document::LineEnding::platform_default();
                let placed =
                    document::save_named(&notes_dir, name, content, "UTF-8", false, line_ending)?;
                set_saved(
                    tab,
                    placed.path,
                    placed.version,
                    "UTF-8",
                    false,
                    line_ending,
                );
            }
        }
        redetect(tab, cx);
        self.message = format!(
            "{} „{}“",
            t("Renamed to", "Umbenannt in"),
            self.tabs[ix].file_name()
        )
        .into();
        Ok(())
    }

    // ---- Sitzung -----------------------------------------------------------

    /// Stellt die letzte Sitzung wieder her. Ungespeicherter Text gewinnt
    /// gegen die Datei; ist die Datei inzwischen von aussen geändert
    /// worden, bleibt der Text trotzdem, und Speichern verweigert das
    /// Überschreiben mit einer Meldung.
    pub(crate) fn restore_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = Session::load(&self.paths.session_file());
        let mut conflicts = Vec::new();
        for entry in session.tabs {
            let Some((init, conflict)) = restore_entry(entry) else {
                continue;
            };
            if conflict {
                conflicts.push(
                    init.path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                );
            }
            let tab = self.make_tab(init, window, cx);
            self.tabs.push(tab);
        }
        if !self.tabs.is_empty() {
            self.active = session.active.min(self.tabs.len() - 1);
        }
        if !conflicts.is_empty() {
            self.message = format!(
                "{}: {} – {}",
                t("Changed outside Rui", "Von aussen geändert"),
                conflicts.join(", "),
                t(
                    "your unsaved text stays, Save As keeps it",
                    "ungespeicherter Stand bleibt, Speichern unter sichert ihn"
                )
            )
            .into();
        }
    }

    /// Hält den Zustand aller Tabs fest. Leere namenlose Tabs zählen nicht.
    pub(crate) fn session(&self, cx: &App) -> Session {
        let mut tabs = Vec::new();
        let mut active = 0;
        for (ix, tab) in self.tabs.iter().enumerate() {
            if self.is_blank(ix, cx) {
                continue;
            }
            if ix == self.active {
                active = tabs.len();
            }
            let editor = tab.editor.read(cx);
            let unsaved = tab.dirty.then(|| editor.text().to_string());
            if tab.path.is_none() && unsaved.as_deref().is_none_or(|t| t.trim().is_empty()) {
                continue;
            }
            tabs.push(TabSession {
                path: tab.path.clone(),
                unsaved,
                cursor: editor.cursor(),
                encoding: tab.doc.as_ref().map(|d| d.encoding.clone()),
                bom: tab.doc.as_ref().is_some_and(|d| d.bom),
                line_ending: tab.doc.as_ref().map(|d| d.line_ending),
                base_version: tab.doc.as_ref().map(|d| d.version.clone()),
                created_at_ms: tab.created_at_ms,
            });
        }
        if !tabs.is_empty() {
            active = active.min(tabs.len() - 1);
        }
        Session { tabs, active }
    }

    pub(crate) fn save_session(&self, cx: &App) -> Result<(), String> {
        self.session(cx).save(&self.paths.session_file())
    }

    pub(crate) fn schedule_session_save(&mut self, cx: &mut Context<Self>) {
        if self.quitting {
            return;
        }
        self.session_save = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SESSION_DELAY).await;
            let _ = this.update(cx, |this, cx| {
                if let Err(e) = this.save_session(cx) {
                    this.message =
                        format!("{}: {e}", t("Session not saved", "Sitzung nicht gesichert"))
                            .into();
                    cx.notify();
                }
            });
        }));
    }

    /// Vor dem Beenden: Notizen speichern, Sitzung sichern. `Err`, wenn die
    /// Sitzung nicht geschrieben werden konnte – dann wäre Ungespeichertes
    /// verloren, und Rui fragt nach.
    pub(crate) fn prepare_quit(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let ids: Vec<u64> = self.tabs.iter().map(|t| t.id).collect();
        for id in ids {
            // Ein Fehler hier ist nicht schlimm: Der Text steht in der Sitzung.
            let _ = self.autosave_now(id, cx);
        }
        self.session_save = None;
        self.save_session(cx)
    }
}

/// Ein Tab aus der Sitzung. `None`, wenn die Datei weg ist und es auch
/// nichts Ungespeichertes zu retten gibt. `true` heisst: Die Datei wurde
/// seit dem ungespeicherten Stand von aussen geändert.
fn restore_entry(entry: TabSession) -> Option<(TabInit, bool)> {
    let TabSession {
        path,
        unsaved,
        cursor,
        encoding,
        bom,
        line_ending,
        base_version,
        created_at_ms,
    } = entry;
    let created_at_ms = if created_at_ms > 0 {
        created_at_ms
    } else {
        now_ms()
    };
    let on_disk = path.as_deref().and_then(|p| read(p).ok());
    let mut conflict = false;
    let (doc, content, dirty) = match (on_disk, unsaved) {
        (Some((doc, content)), None) => (Some(doc), content, false),
        (None, None) => return None,
        (on_disk, Some(text)) => {
            // Ungespeichertes gewinnt, mit dem Encoding, das es hatte.
            let doc = on_disk.map(|(mut doc, _)| {
                if let Some(base) = base_version {
                    conflict = base != doc.version;
                    doc.version = base;
                }
                if let Some(e) = encoding {
                    doc.encoding = e;
                }
                doc.bom = bom;
                if let Some(le) = line_ending {
                    doc.line_ending = le;
                }
                doc
            });
            (doc, text, true)
        }
    };
    Some((
        TabInit {
            path,
            doc,
            content,
            dirty,
            created_at_ms,
            cursor,
        },
        conflict,
    ))
}

/// Nach dem ersten Speichern einer Notiz: Pfad und Revision eintragen.
fn set_saved(
    tab: &mut Tab,
    path: PathBuf,
    version: document::FileVersion,
    encoding: &str,
    bom: bool,
    line_ending: document::LineEnding,
) {
    tab.doc = Some(Document {
        path: Some(path.to_string_lossy().into()),
        content: String::new(),
        encoding: encoding.into(),
        bom,
        line_ending,
        read_only: false,
        mtime_ms: 0,
        version,
    });
    tab.path = Some(path);
    tab.dirty = false;
}

/// Neuer Name → Sprache neu erkennen.
pub(crate) fn redetect(tab: &mut Tab, cx: &mut App) {
    let first = tab.editor.read(cx).text().slice_line(0).to_string();
    let language = language::detect(tab.path.as_deref(), &first);
    if language != tab.language {
        tab.language = language;
        let id = language.id;
        tab.editor.update(cx, |s, cx| s.set_highlighter(id, cx));
    }
}

/// Schreibt einen Tab über `rui-core` nach `path`: Encoding, BOM und
/// Zeilenende bleiben erhalten. Am eigenen Pfad werden fremde Änderungen
/// abgewiesen; ein neuer Pfad (Speichern unter) darf eine Datei ersetzen,
/// das hat der Systemdialog schon bestätigt.
pub(crate) fn write_tab(tab: &mut Tab, path: &Path, cx: &App) -> Result<(), String> {
    let content = tab.editor.read(cx).text().to_string();
    let same_file = tab.path.as_deref() == Some(path);
    let (encoding, bom, line_ending) = match &tab.doc {
        Some(d) => (d.encoding.clone(), d.bom, d.line_ending),
        None => (
            "UTF-8".to_string(),
            false,
            document::LineEnding::platform_default(),
        ),
    };
    let precondition = match &tab.doc {
        Some(d) if same_file && d.path.is_some() => SavePrecondition::Unchanged {
            version: d.version.clone(),
        },
        _ if path.exists() => SavePrecondition::Any,
        _ => SavePrecondition::Missing,
    };
    let outcome = document::save_file(
        path.to_string_lossy().into(),
        content,
        encoding.clone(),
        bom,
        line_ending,
        precondition,
    )
    .map_err(crate::i18n::error)?;
    tab.doc = Some(Document {
        path: Some(path.to_string_lossy().into()),
        content: String::new(),
        encoding,
        bom,
        line_ending,
        read_only: false,
        mtime_ms: outcome.mtime_ms,
        version: outcome.version,
    });
    tab.dirty = false;
    Ok(())
}

/// Tabbreite und Tabulator/Leerzeichen aus den Einstellungen.
pub(crate) fn tab_size(prefs: &rui_core::settings::Settings) -> TabSize {
    TabSize {
        tab_size: prefs.tab_size as usize,
        hard_tabs: !prefs.insert_spaces,
    }
}

#[cfg(test)]
mod tests {
    use super::offset_to_position;

    #[test]
    fn offset_zu_position() {
        let p = offset_to_position("ab\nGrüezi\nx", 8);
        assert_eq!((p.line, p.character), (1, 4));
        // Mitten in einem Umlaut: zurück an die Zeichengrenze.
        let p = offset_to_position("ü", 1);
        assert_eq!((p.line, p.character), (0, 0));
        let p = offset_to_position("abc", 99);
        assert_eq!((p.line, p.character), (0, 3));
    }
}
