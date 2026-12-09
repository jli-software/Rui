//! Das Fenster: Tab-Leiste, ein Editor pro Tab, darunter die Statusleiste.
//!
//! Alle Farben kommen aus `cx.theme()` (siehe `theme.rs`).

use std::path::PathBuf;

use gpui_kit::component::input::{Editor, EditorState, GutterStyle, Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rui_core::document::{self, Document};
use rui_core::language::Language;
use rui_core::session::Paths;

use crate::i18n::t;
use crate::settings::AppSettings;
use crate::{
    OpenSettings, START, SelectTheme, ShowSearch, ToggleWrap, epoch_ms, scroll_bench, theme, vim,
};
use gpui_kit::component::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::tooltip::Tooltip;
use rui_core::settings::Settings;

/// Ab dieser Grösse startet eine Datei ohne Zeilenumbruch: Der Umbruch
/// misst jede Zeile, bei 50 MB kostet das ~3 s beim Öffnen.
pub const WRAP_LIMIT_BYTES: usize = 5 * 1024 * 1024;

/// Ein Tab: eigener Editor, also eigener Cursor und eigenes Undo.
pub struct Tab {
    pub(crate) id: u64,
    pub(crate) editor: Entity<EditorState>,
    pub(crate) path: Option<PathBuf>,
    pub(crate) doc: Option<Document>,
    pub(crate) language: &'static Language,
    pub(crate) dirty: bool,
    /// Zeilenumbruch in diesem Tab tatsächlich an.
    pub(crate) wrap: bool,
    /// Entstehungszeit, ergibt den Namen einer neuen Notiz.
    pub(crate) created_at_ms: i64,
    /// Wartet auf eine Tipp-Pause, dann speichert sich die Notiz selbst.
    pub(crate) autosave: Option<Task<()>>,
    pub(crate) _changes: Subscription,
}

impl Tab {
    pub(crate) fn file_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| t("Untitled", "Unbenannt").into())
    }
}

/// Offenes Umbenennen-Feld in einem Tab.
pub struct Renaming {
    pub(crate) tab: u64,
    pub(crate) input: Entity<InputState>,
    pub(crate) _events: Subscription,
}

pub struct Rui {
    pub(crate) tabs: Vec<Tab>,
    pub(crate) active: usize,
    pub(crate) next_id: u64,
    pub(crate) paths: Paths,
    /// Die Einstellungen, die zuletzt auf die Tabs angewendet wurden.
    applied: Settings,
    /// Fensterrahmen, wie beim Start aufgelöst.
    frame: crate::decoration::Resolved,
    pub(crate) message: SharedString,
    pub(crate) vim: Option<vim::Vim>,
    /// Beenden ist bestätigt: Das Schliessen des Fensters nicht mehr aufhalten.
    pub(crate) quitting: bool,
    /// Offener „Gehe zu Zeile“-Dialog.
    pub(crate) go_to_line: Option<Subscription>,
    pub(crate) renaming: Option<Renaming>,
    /// Ordner aus `rui ORDNER`: Quick Open sucht ab dann auch dort.
    pub(crate) folder: Option<PathBuf>,
    /// Gedrosseltes Schreiben der Sitzung.
    pub(crate) session_save: Option<Task<()>>,
    /// Zuletzt gesetzter Fenstertitel.
    title: String,
    measured: bool,
    _subscriptions: Vec<Subscription>,
}

impl Rui {
    /// Öffnet die letzte Sitzung und dazu die Dateien aus `open` (z. B.
    /// von der Kommandozeile); die letzte davon wird aktiv.
    pub fn new(
        paths: Paths,
        open: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Hell/Dunkel des Systems live übernehmen.
        let appearance =
            cx.observe_window_appearance(window, |_, window, cx| theme::sync(Some(window), cx));
        // Geänderte Einstellungen sofort auf alle Tabs anwenden.
        let prefs = cx.observe_global_in::<AppSettings>(window, |this, window, cx| {
            this.apply_settings(window, cx)
        });
        // Fenster schliessen: Sitzung sichern, nur wenn das scheitert fragen.
        let weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |this, cx| this.should_close(window, cx))
                .unwrap_or(true)
        });
        let vim = std::env::var_os("RUI_VIM").map(|_| vim::Vim::default());
        // Der Interceptor gilt app-weit. Mit mehreren Fenstern muss hier
        // das Fenster verglichen werden.
        let weak = cx.entity().downgrade();
        let intercept = cx.intercept_keystrokes(move |event, window, cx| {
            let _ = weak.update(cx, |this, cx| {
                vim::Vim::on_keystroke(this, &event.keystroke, window, cx)
            });
        });
        let mut this = Self {
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            paths,
            applied: crate::settings::get(cx).clone(),
            frame: crate::decoration::resolve(rui_core::settings::Decoration::Native),
            message: SharedString::default(),
            vim,
            quitting: false,
            go_to_line: None,
            renaming: None,
            folder: None,
            session_save: None,
            title: String::new(),
            measured: false,
            _subscriptions: vec![appearance, prefs, intercept],
        };
        if let Some(e) = cx.global::<AppSettings>().error.clone() {
            this.message = format!(
                "{}: {e}",
                t("Settings not read", "Einstellungen nicht gelesen")
            )
            .into();
        }
        let first_start = !this.paths.session_file().exists();
        this.restore_session(window, cx);
        #[cfg(target_os = "macos")]
        this.auto_install_cli(first_start);
        #[cfg(not(target_os = "macos"))]
        let _ = first_start;
        for path in open {
            this.open_path(path, window, cx);
        }
        if this.tabs.is_empty() {
            this.new_tab(window, cx);
        }
        this.focus_active(window, cx);
        this
    }

    /// Setzt den Fensterrahmen, mit dem das Fenster geöffnet wurde.
    pub fn with_frame(mut self, frame: crate::decoration::Resolved) -> Self {
        self.frame = frame;
        self
    }

    pub(crate) fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    pub(crate) fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    /// Der Editor des aktiven Tabs.
    pub(crate) fn editor(&self) -> &Entity<EditorState> {
        &self.tab().editor
    }

    pub(crate) fn index_of(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    pub(crate) fn focus_active(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor().update(cx, |s, cx| s.focus(window, cx));
    }

    /// Schaltet den Umbruch im aktiven Tab um und merkt ihn als
    /// Einstellung für alle Tabs (grosse Dateien bleiben ohne).
    fn toggle_wrap(&mut self, _: &ToggleWrap, window: &mut Window, cx: &mut Context<Self>) {
        let wrap = !self.tab().wrap;
        self.tab_mut().wrap = wrap;
        self.editor()
            .update(cx, |s, cx| s.set_soft_wrap(wrap, window, cx));
        self.message = if wrap {
            t("Word wrap on", "Zeilenumbruch an")
        } else {
            t("Word wrap off", "Zeilenumbruch aus")
        }
        .into();
        if let Err(e) = crate::settings::update(cx, |s| s.word_wrap = wrap) {
            self.message = e.into();
        }
        cx.notify();
    }

    /// Überträgt geänderte Einstellungen auf alle offenen Tabs.
    pub(crate) fn apply_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = crate::settings::get(cx).clone();
        let before = std::mem::replace(&mut self.applied, now.clone());
        if now.notes_folder != before.notes_folder && std::env::var_os("RUI_NOTES_DIR").is_none() {
            self.paths.notes_dir = now
                .notes_folder
                .clone()
                .unwrap_or_else(Paths::default_notes_dir);
        }
        let active = self.active;
        for (ix, tab) in self.tabs.iter_mut().enumerate() {
            let editor = tab.editor.clone();
            if now.line_numbers != before.line_numbers {
                editor.update(cx, |s, cx| s.set_line_number(now.line_numbers, window, cx));
            }
            if (now.tab_size, now.insert_spaces) != (before.tab_size, before.insert_spaces) {
                editor.update(cx, |s, cx| s.set_tab_size(crate::tabs::tab_size(&now), cx));
            }
            if now.word_wrap != before.word_wrap && tab.wrap != now.word_wrap {
                // Grosse Dateien bekommen den Umbruch nur, wenn sie gerade
                // offen sind – dann hat ihn jemand bewusst eingeschaltet.
                let big = editor.read(cx).text().len() > WRAP_LIMIT_BYTES;
                if !now.word_wrap || !big || ix == active {
                    tab.wrap = now.word_wrap;
                    editor.update(cx, |s, cx| s.set_soft_wrap(now.word_wrap, window, cx));
                }
            }
        }
        cx.notify();
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rui = cx.entity().downgrade();
        let theme = cx.theme();
        let tabs = self.tabs.iter().enumerate().map(|(ix, tab)| {
            let active = ix == self.active;
            let id = tab.id;
            let renaming = self.renaming.as_ref().filter(|r| r.tab == id);
            let label = match renaming {
                Some(r) => div()
                    .flex_1()
                    .min_w(px(220.))
                    .debug_selector(|| "tab-rename".into())
                    .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            cx.stop_propagation();
                            this.cancel_rename(window, cx);
                        }
                    }))
                    .child(Input::new(&r.input).xsmall())
                    .into_any_element(),
                None => div()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .when(tab.dirty, |d| d.italic())
                    .child(tab.file_name())
                    .into_any_element(),
            };
            div()
                .id(("tab", id))
                .debug_selector(move || format!("tab-{ix}"))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap_1p5()
                .h_full()
                // Beim Umbenennen darf der Tab breiter werden: Man soll den
                // ganzen Namen sehen, den man ändert.
                .max_w(px(if renaming.is_some() { 380. } else { 200. }))
                .pl_2()
                .pr_1p5()
                .border_r_1()
                .border_color(theme.border)
                .whitespace_nowrap()
                .text_color(if active {
                    theme.tab_active_foreground
                } else {
                    theme.tab_foreground
                })
                .bg(if active { theme.tab_active } else { theme.tab })
                .when(!active, |d| d.hover(|s| s.bg(theme.secondary_hover)))
                // Der aktive Tab trägt die Akzentfarbe als Strich oben, nicht
                // als Fläche – wie in 0.6.x.
                .when(active, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .h(px(2.))
                            .bg(theme.primary),
                    )
                })
                // Der Punkt steht immer im Layout, sonst spränge der Tab beim
                // ersten Tastendruck in der Breite.
                .child(
                    div()
                        .flex_none()
                        .w(px(6.))
                        .text_color(theme.primary)
                        .child(if tab.dirty { "●" } else { "" }),
                )
                .child(label)
                .child(
                    div()
                        .id(("tab-close", id))
                        .debug_selector(move || format!("tab-close-{ix}"))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(18.))
                        .rounded_sm()
                        .text_color(theme.muted_foreground)
                        .when(!active, |d| d.invisible())
                        .group_hover("tab", |s| s.visible())
                        .hover(|s| s.bg(theme.danger).text_color(theme.danger_foreground))
                        .child("×")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_tab(id, window, cx);
                        })),
                )
                .group("tab")
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.close_tab(id, window, cx);
                    }),
                )
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if let Some(ix) = this.index_of(id) {
                        this.activate(ix, window, cx);
                        if event.click_count() == 2 {
                            this.start_rename(window, cx);
                        }
                    }
                }))
                .context_menu({
                    let rui = rui.clone();
                    let saved = tab.path.is_some();
                    move |menu, _, _| crate::reveal::menu(menu, rui.clone(), id, saved, true)
                })
        });
        div()
            .flex()
            .flex_none()
            .h(px(30.))
            .bg(theme.tab_bar)
            .border_b_1()
            .border_color(theme.border)
            .text_xs()
            .child(
                div()
                    .id("tab-list")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_x_scroll()
                    .children(tabs)
                    // Doppelklick auf die freie Fläche: neuer Tab (wie 0.6.2).
                    .child(
                        div()
                            .id("tab-space")
                            .debug_selector(|| "tab-space".into())
                            .flex_1()
                            .min_w(px(24.))
                            .h_full()
                            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                                if event.click_count() == 2 {
                                    this.new_tab(window, cx);
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .id("tab-new")
                    .debug_selector(|| "tab-new".into())
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .w(px(30.))
                    .h_full()
                    .border_l_1()
                    .border_color(theme.border)
                    .text_color(theme.muted_foreground)
                    .hover(|s| s.bg(theme.secondary_hover).text_color(theme.foreground))
                    .child("+")
                    .on_click(cx.listener(|this, _, window, cx| this.new_tab(window, cx))),
            )
    }

    /// Statusleiste wie 0.6.x: links Vim-Modus und Meldungen, rechts Datei,
    /// Zeilen, Position, Sprache, Encoding, Zeilenende und drei Knöpfe.
    fn render_status(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let tab = self.tab();
        let state = tab.editor.read(cx);
        let pos = state.cursor_position();
        let lines = gpui_kit::component::input::RopeExt::lines_len(state.text());
        let (encoding, ending) = match &tab.doc {
            Some(d) => (
                format!("{}{}", d.encoding, if d.bom { " BOM" } else { "" }),
                format!("{:?}", d.line_ending).to_uppercase(),
            ),
            None => (
                "UTF-8".into(),
                format!("{:?}", document::LineEnding::platform_default()).to_uppercase(),
            ),
        };
        let item = |text: String| div().flex_none().child(text);
        let left = h_row()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .when_some(self.vim.as_ref(), |row, vim| {
                row.child(
                    div()
                        .flex_none()
                        .px_1()
                        .rounded_sm()
                        .bg(theme.primary)
                        .text_color(theme.primary_foreground)
                        .child(vim.label()),
                )
            })
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(self.message.clone()),
            );
        let id = tab.id;
        let saved = tab.path.is_some();
        let rui = cx.entity().downgrade();
        let file = h_row()
            .id("status-file")
            .debug_selector(|| "status-file".into())
            .flex_none()
            .gap_1()
            .max_w(px(260.))
            .px_1()
            .rounded_sm()
            .when(saved, |row| {
                row.cursor_pointer()
                    .hover(|s| s.bg(theme.secondary_hover))
                    .tooltip(|window, cx| {
                        Tooltip::new(t(
                            "Click: copy path · Right-click: more",
                            "Klick: Pfad kopieren · Rechtsklick: mehr",
                        ))
                        .build(window, cx)
                    })
            })
            .on_click(cx.listener(move |this, _, _, cx| this.copy_path(id, cx)))
            .text_color(if tab.dirty {
                theme.primary
            } else {
                theme.foreground
            })
            .when(tab.dirty, |row| row.child("●"))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(tab.file_name()),
            )
            .context_menu(move |menu, _, _| crate::reveal::menu(menu, rui.clone(), id, saved, false));
        let button = |id: &'static str,
                      icon: IconName,
                      tip: &'static str,
                      action: fn() -> Box<dyn Action>| {
            div().debug_selector(move || id.into()).child(
                Button::new(id)
                    .ghost()
                    .xsmall()
                    .icon(icon)
                    .tooltip(tip)
                    .on_click(move |_, window, cx| window.dispatch_action(action(), cx)),
            )
        };
        let right = h_row()
            .flex_none()
            .gap_3()
            .child(file)
            .child(item(match crate::i18n::get() {
                crate::i18n::Lang::En if lines == 1 => "1 line".to_string(),
                crate::i18n::Lang::En => format!("{lines} lines"),
                crate::i18n::Lang::De if lines == 1 => "1 Zeile".to_string(),
                crate::i18n::Lang::De => format!("{lines} Zeilen"),
            }))
            .child(item(format!(
                "{} {}, {} {}",
                t("Ln", "Zeile"),
                pos.line + 1,
                t("Col", "Spalte"),
                pos.character + 1
            )))
            .child(item(tab.language.name.to_string()))
            .child(item(encoding))
            .child(item(ending))
            .when(!tab.wrap, |row| {
                row.child(item(t("No wrap", "Kein Umbruch").into()))
            })
            .child(
                h_row()
                    .flex_none()
                    .gap_0p5()
                    .pl_2()
                    .border_l_1()
                    .border_color(theme.border)
                    .child(button(
                        "status-search",
                        IconName::Search,
                        t("Commands and shortcuts", "Befehle und Kürzel"),
                        || Box::new(ShowSearch),
                    ))
                    .child(button(
                        "status-theme",
                        IconName::Palette,
                        t("Choose theme", "Theme wählen"),
                        || Box::new(SelectTheme),
                    ))
                    .child(button(
                        "status-settings",
                        IconName::Settings,
                        t("Settings", "Einstellungen"),
                        || Box::new(OpenSettings),
                    )),
            );
        h_row()
            .flex_none()
            .h(px(26.))
            .pl_3()
            .pr_1()
            .gap_3()
            .border_t_1()
            .border_color(theme.status_bar_border)
            .bg(theme.status_bar)
            .text_color(theme.muted_foreground)
            .text_xs()
            .whitespace_nowrap()
            .child(left)
            .child(right)
    }
}

impl Rui {
    /// Ruis eigene Titelleiste (Windows, oder auf Wunsch): Dateiname mittig,
    /// Fensterknöpfe von gpui-kit. Schliessen läuft über `should_close`.
    fn render_title_bar(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let tab = self.tab();
        gpui_kit::component::TitleBar::new()
            .bg(theme.title_bar)
            .border_color(theme.title_bar_border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .justify_center()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(format!(
                        "{}{} – Rui",
                        if tab.dirty { "● " } else { "" },
                        tab.file_name()
                    )),
            )
    }

    /// Der Editor des aktiven Tabs mit Schrift und Grösse aus den
    /// Einstellungen.
    fn render_editor(&self, cx: &App) -> impl IntoElement {
        let prefs = crate::settings::get(cx);
        Editor::new(self.editor())
            .bordered(false)
            .h_full()
            // Luft wie in 0.6.x: Zeilennummern mit Abstand zum Text,
            // etwas höhere Zeilen, ein Rand oben.
            .gutter_style(GutterStyle::default().with_gap(px(14.)))
            .line_height(relative(1.6))
            .pt_1p5()
            .pl_1()
            .text_size(px(prefs.font_size))
            .when(!prefs.font_family.trim().is_empty(), |e| {
                e.font_family(SharedString::from(prefs.font_family.trim().to_string()))
            })
    }
}

/// Eine Zeile mit Abstand, vertikal mittig.
fn h_row() -> Div {
    div().flex().flex_row().items_center().gap_2()
}

impl Render for Rui {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.measured && std::env::var_os("RUI_MEASURE").is_some() {
            self.measured = true;
            let editor = self.editor().clone();
            window.on_next_frame(move |window, cx| {
                let start = START.get().map(|s| s.elapsed().as_millis()).unwrap_or(0);
                eprintln!(
                    "measure first_frame_ms={start} first_frame_epoch_ms={}",
                    epoch_ms()
                );
                if let Some(step) = std::env::var("RUI_SCROLL")
                    .ok()
                    .and_then(|v| v.parse().ok())
                {
                    scroll_bench(editor, step, window, cx);
                } else if std::env::var_os("RUI_QUIT").is_some() {
                    cx.quit();
                }
            });
        }
        let dirty = self.tab().dirty;
        let title = format!(
            "{}{} – Rui",
            if dirty { "● " } else { "" },
            self.tab().file_name()
        );
        if title != self.title {
            window.set_window_title(&title);
            window.set_window_edited(dirty);
            self.title = title;
        }
        // Bei einem einzigen Tab bleibt die Leiste weg (wie 0.6.x) – ausser
        // beim Umbenennen, das in der Leiste stattfindet.
        let show_tabs = self.tabs.len() > 1 || self.renaming.is_some();
        let theme = cx.theme();
        div()
            .id("rui")
            .key_context("Rui")
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_action(cx.listener(Self::on_new))
            .on_action(cx.listener(Self::on_open))
            .on_action(cx.listener(Self::on_quick_open))
            .on_action(cx.listener(Self::on_show_search))
            .on_action(cx.listener(Self::on_select_theme))
            .on_action(cx.listener(Self::on_open_settings))
            .on_action(cx.listener(Self::on_save))
            .on_action(cx.listener(Self::on_save_as))
            .on_action(cx.listener(Self::on_close_tab))
            .on_action(cx.listener(Self::on_rename_tab))
            .on_action(cx.listener(Self::on_next_tab))
            .on_action(cx.listener(Self::on_prev_tab))
            .on_action(cx.listener(Self::on_activate_tab))
            .on_action(cx.listener(Self::on_go_to_line))
            .on_action(cx.listener(Self::on_quit))
            .on_action(cx.listener(Self::toggle_wrap))
            .on_action(cx.listener(Self::on_install_cli))
            .on_action(cx.listener(Self::on_uninstall_cli))
            .on_action(cx.listener(Self::on_default_app))
            .on_action(cx.listener(Self::on_copy_path))
            .on_action(cx.listener(Self::on_reveal))
            .when(
                crate::decoration::draws_title_bar(self.frame, window),
                |d| d.child(self.render_title_bar(cx)),
            )
            .when(show_tabs, |d| d.child(self.render_tabs(cx)))
            .child(div().flex_1().min_h_0().child(self.render_editor(cx)))
            .child(self.render_status(cx))
    }
}
