//! Der Einstellungsdialog (`Cmd/Ctrl+I`, auf dem Mac auch `Cmd+,`).
//!
//! Baut auf gpui-kits `Settings` (Seiten links, Suche oben). Jede Änderung
//! geht sofort über `settings::update`: gespeichert und überall angewendet,
//! ohne „OK“-Knopf.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::setting::{
    NumberFieldOptions, SettingField, SettingGroup, SettingItem, SettingPage, Settings,
    SettingsState,
};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rui_core::settings::{
    AppearanceSetting, Decoration, NoteExtension, Settings as Prefs, UiLanguage,
};

use crate::OpenSettings;
use crate::i18n::t;
use crate::settings::{get, update};
use crate::view::Rui;

/// Speichert eine Änderung; ein Schreibfehler landet im Terminal, die
/// Änderung gilt trotzdem.
fn set(cx: &mut App, change: impl FnOnce(&mut Prefs)) {
    if let Err(e) = update(cx, change) {
        eprintln!("Einstellungen nicht gespeichert: {e}");
    }
    cx.refresh_windows();
}

fn options(items: &[(&'static str, &'static str)]) -> Vec<(SharedString, SharedString)> {
    items
        .iter()
        .map(|(value, label)| (SharedString::from(*value), SharedString::from(*label)))
        .collect()
}

impl Rui {
    pub(crate) fn on_open_settings(
        &mut self,
        _: &OpenSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx) {
            return;
        }
        let rui = cx.entity().downgrade();
        let view = cx.new(|cx| SettingsView::new(rui, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.w(px(760.)).p_0().child(
                div()
                    .debug_selector(|| "settings".into())
                    .h(px(480.))
                    .child(view.clone()),
            )
        });
    }
}

pub struct SettingsView {
    state: Entity<SettingsState>,
    rui: WeakEntity<Rui>,
}

impl SettingsView {
    fn new(rui: WeakEntity<Rui>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            state: cx.new(|cx| SettingsState::new(window, cx)),
            rui,
        }
    }

    fn appearance_page(&self, cx: &App) -> SettingPage {
        let themes: Vec<(SharedString, SharedString)> = cx
            .global::<crate::theme::Themes>()
            .families
            .iter()
            .map(|f| (f.name.clone().into(), f.name.clone().into()))
            .collect();
        SettingPage::new(t("Appearance", "Darstellung"))
            .resettable(false)
            .group(
                SettingGroup::new()
                    .item(
                        SettingItem::new(
                            "Theme",
                            SettingField::scrollable_dropdown(
                                themes,
                                |cx| get(cx).theme.clone().into(),
                                |v, cx| set(cx, |s| s.theme = v.to_string()),
                            ),
                        )
                        .description(t(
                            "Also via Cmd/Ctrl+K → Choose theme, with live preview.",
                            "Auch über Cmd/Ctrl+K → Theme wählen, mit Vorschau.",
                        )),
                    )
                    .item(SettingItem::new(
                        t("Light or dark", "Hell oder dunkel"),
                        SettingField::dropdown(
                            options(&[
                                ("system", t("Like the system", "Wie das System")),
                                ("light", t("Light", "Hell")),
                                ("dark", t("Dark", "Dunkel")),
                            ]),
                            |cx| {
                                match get(cx).appearance {
                                    AppearanceSetting::System => "system",
                                    AppearanceSetting::Light => "light",
                                    AppearanceSetting::Dark => "dark",
                                }
                                .into()
                            },
                            |v, cx| {
                                let a = match v.as_ref() {
                                    "light" => AppearanceSetting::Light,
                                    "dark" => AppearanceSetting::Dark,
                                    _ => AppearanceSetting::System,
                                };
                                set(cx, |s| s.appearance = a)
                            },
                        ),
                    )),
            )
            .group(
                SettingGroup::new()
                    .title(t("Text", "Text"))
                    .item(
                        SettingItem::new(
                            t("Font", "Schriftart"),
                            SettingField::input(
                                |cx| get(cx).font_family.clone().into(),
                                |v, cx| set(cx, |s| s.font_family = v.to_string()),
                            )
                            .w(px(200.)),
                        )
                        .description(t(
                            "Name of an installed monospace font. Empty: Rui's default.",
                            "Name einer installierten Monospace-Schrift. Leer: Ruis Standard.",
                        )),
                    )
                    .item(SettingItem::new(
                        t("Font size", "Schriftgrösse"),
                        SettingField::number_input(
                            NumberFieldOptions {
                                min: 8.,
                                max: 40.,
                                step: 1.,
                            },
                            |cx| get(cx).font_size as f64,
                            |v, cx| set(cx, |s| s.font_size = v as f32),
                        ),
                    ))
                    .item(SettingItem::new(
                        t("Line numbers", "Zeilennummern"),
                        SettingField::switch(
                            |cx| get(cx).line_numbers,
                            |v, cx| set(cx, |s| s.line_numbers = v),
                        ),
                    ))
                    .item(
                        SettingItem::new(
                            t("Word wrap", "Zeilenumbruch"),
                            SettingField::switch(
                                |cx| get(cx).word_wrap,
                                |v, cx| set(cx, |s| s.word_wrap = v),
                            ),
                        )
                        .description(if cfg!(target_os = "macos") {
                            t(
                                "Ctrl+Z switches it in the open tab.",
                                "Ctrl+Z schaltet im offenen Tab um.",
                            )
                        } else {
                            t(
                                "Alt+Z switches it in the open tab.",
                                "Alt+Z schaltet im offenen Tab um.",
                            )
                        }),
                    ),
            )
    }

    fn editor_page(&self) -> SettingPage {
        SettingPage::new(t("Typing", "Eingabe"))
            .resettable(false)
            .group(
                SettingGroup::new()
                    .item(SettingItem::new(
                        t("Tab width", "Tabbreite"),
                        SettingField::number_input(
                            NumberFieldOptions {
                                min: 1.,
                                max: 16.,
                                step: 1.,
                            },
                            |cx| get(cx).tab_size as f64,
                            |v, cx| set(cx, |s| s.tab_size = v as u8),
                        ),
                    ))
                    .item(SettingItem::new(
                        t("Tab key inserts spaces", "Tab-Taste fügt Leerzeichen ein"),
                        SettingField::switch(
                            |cx| get(cx).insert_spaces,
                            |v, cx| set(cx, |s| s.insert_spaces = v),
                        ),
                    )),
            )
    }

    fn notes_page(&self) -> SettingPage {
        let rui = self.rui.clone();
        SettingPage::new(t("Notes", "Notizen"))
            .resettable(false)
            .group(
                SettingGroup::new()
                    .description(t(
                        "Untitled tabs and files in this folder save themselves.",
                        "Namenlose Tabs und Dateien in diesem Ordner speichern sich selbst.",
                    ))
                    .item(SettingItem::new(
                        t("Notes folder", "Notizen-Ordner"),
                        SettingField::render(move |_, _, cx| {
                            let folder = rui
                                .upgrade()
                                .map(|r| r.read(cx).paths.notes_dir.display().to_string())
                                .unwrap_or_default();
                            let custom = get(cx).notes_folder.is_some();
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .child(
                                    div()
                                        .min_w_0()
                                        .max_w(px(260.))
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(folder),
                                )
                                .child(
                                    Button::new("notes-choose")
                                        .outline()
                                        .small()
                                        .label(t("Choose …", "Wählen …"))
                                        .on_click(|_, _, cx| choose_notes_folder(cx)),
                                )
                                .when(custom, |row| {
                                    row.child(
                                        Button::new("notes-default")
                                            .ghost()
                                            .small()
                                            .label(t("Default", "Standard"))
                                            .on_click(|_, _, cx| {
                                                set(cx, |s| s.notes_folder = None)
                                            }),
                                    )
                                })
                        }),
                    ))
                    .item(SettingItem::new(
                        t("New notes as", "Neue Notizen als"),
                        SettingField::dropdown(
                            options(&[
                                ("md", "Markdown (.md)"),
                                ("txt", t("Text (.txt)", "Text (.txt)")),
                            ]),
                            |cx| get(cx).note_extension.as_str().into(),
                            |v, cx| {
                                let e = if v.as_ref() == "txt" {
                                    NoteExtension::Txt
                                } else {
                                    NoteExtension::Md
                                };
                                set(cx, |s| s.note_extension = e)
                            },
                        ),
                    )),
            )
    }

    fn general_page(&self) -> SettingPage {
        let rui = self.rui.clone();
        SettingPage::new(t("General", "Allgemein"))
            .resettable(false)
            .group(
                SettingGroup::new()
                    .item(SettingItem::new(
                        t("Language", "Sprache"),
                        SettingField::dropdown(
                            options(&[
                                ("auto", t("Like the system", "Wie das System")),
                                ("en", "English"),
                                ("de", "Deutsch"),
                            ]),
                            |cx| {
                                match get(cx).language {
                                    UiLanguage::Auto => "auto",
                                    UiLanguage::En => "en",
                                    UiLanguage::De => "de",
                                }
                                .into()
                            },
                            |v, cx| {
                                let l = match v.as_ref() {
                                    "en" => UiLanguage::En,
                                    "de" => UiLanguage::De,
                                    _ => UiLanguage::Auto,
                                };
                                set(cx, |s| s.language = l)
                            },
                        ),
                    ))
                    .item(
                        SettingItem::new(
                            t("Window frame", "Fensterrahmen"),
                            SettingField::dropdown(
                                options(&[
                                    ("auto", t("Automatic", "Automatisch")),
                                    ("native", t("System title bar", "Titelleiste des Systems")),
                                    ("custom", t("Rui title bar", "Titelleiste von Rui")),
                                    ("none", t("None", "Keiner")),
                                ]),
                                |cx| {
                                    match get(cx).decoration {
                                        Decoration::Auto => "auto",
                                        Decoration::Native => "native",
                                        Decoration::Custom => "custom",
                                        Decoration::None => "none",
                                    }
                                    .into()
                                },
                                |v, cx| {
                                    let d = match v.as_ref() {
                                        "native" => Decoration::Native,
                                        "custom" => Decoration::Custom,
                                        "none" => Decoration::None,
                                        _ => Decoration::Auto,
                                    };
                                    set(cx, |s| s.decoration = d)
                                },
                            ),
                        )
                        .description(crate::decoration::describe(auto_decoration())),
                    ),
            )
            .group(
                SettingGroup::new()
                    .title(t("Files", "Dateien"))
                    .item(SettingItem::render(move |_, _, _| {
                        let rui = rui.clone();
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("open-settings-file")
                                    .outline()
                                    .small()
                                    .label(t("Open settings.toml", "settings.toml öffnen"))
                                    .on_click(move |_, window, cx| {
                                        let path = cx
                                            .global::<crate::settings::AppSettings>()
                                            .path
                                            .clone();
                                        window.close_dialog(cx);
                                        let _ =
                                            rui.update(cx, |r, cx| r.open_path(path, window, cx));
                                    }),
                            )
                            .child(
                                Button::new("reveal-themes")
                                    .outline()
                                    .small()
                                    .label(t("Show theme folder", "Theme-Ordner zeigen"))
                                    .on_click(|_, _, cx| {
                                        let dir = cx.global::<crate::theme::Themes>().dir.clone();
                                        let _ = std::fs::create_dir_all(&dir);
                                        cx.reveal_path(&dir);
                                    }),
                            )
                    })),
            )
    }
}

/// Die Fensterdekoration, wie sie gerade aufgelöst wird (für den Hinweis).
fn auto_decoration() -> crate::decoration::Resolved {
    crate::decoration::resolve(Decoration::Auto)
}

/// Systemdialog für den Notizen-Ordner.
fn choose_notes_folder(cx: &mut App) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(t("Use as notes folder", "Als Notizen-Ordner nehmen").into()),
    });
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(mut chosen))) = paths.await
            && let Some(folder) = chosen.pop()
        {
            cx.update(|cx| set(cx, |s| s.notes_folder = Some(folder)));
        }
    })
    .detach();
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Settings::new("rui-settings")
            .state(&self.state)
            .sidebar_width(px(180.))
            .with_size(gpui_kit::component::Size::Small)
            .page(self.appearance_page(cx))
            .page(self.editor_page())
            .page(self.notes_page())
            .page(self.general_page())
    }
}
