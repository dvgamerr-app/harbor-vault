//! Theme, zoom and window order, shared by every account on this device.
use super::*;
use harbor_vault::locale::{self, tr, tr_message};
use harbor_vault::vault_appearance::{Preferences, Store, ThemeChoice};

pub(super) struct AppearanceUi {
    store: Option<Store>,
    pub(super) preferences: Preferences,
    error: String,
    language: Entity<SelectState<SearchableVec<FormChoice>>>,
    _language_subscription: Subscription,
}
impl AppearanceUi {
    pub(super) fn new(window: &mut Window, cx: &mut Context<VaultUi>) -> Self {
        let language = cx.new(|cx| {
            SelectState::new(SearchableVec::new(Vec::new()), None, window, cx).searchable(true)
        });
        let language_subscription = cx.subscribe_in(
            &language,
            window,
            |this,
             _,
             event: &gpui_component::select::SelectEvent<SearchableVec<FormChoice>>,
             window,
             cx| {
                let gpui_component::select::SelectEvent::Confirm(Some(code)) = event else {
                    return;
                };
                let code = code.to_string();
                this.change_appearance(|saved| saved.language = code, window, cx);
                locale::set(&this.appearance.preferences.language);
                this.appearance.show_language(window, cx);
                window.refresh();
            },
        );
        let mut this = Self {
            language,
            _language_subscription: language_subscription,
            store: None,
            preferences: Preferences::default(),
            error: String::new(),
        };
        match harbor_vault::window_state::application_path().and_then(Store::new) {
            Ok(store) => {
                match store.load() {
                    Ok(preferences) => this.preferences = preferences,
                    Err(error) => {
                        this.error = format!("Appearance preference could not be loaded: {error:#}")
                    }
                }
                this.store = Some(store);
            }
            Err(error) => this.error = format!("Appearance preference is unavailable: {error:#}"),
        }
        locale::set(&this.preferences.language);
        this.show_language(window, cx);
        this
    }

    fn show_language(&self, window: &mut Window, cx: &mut App) {
        let selected = SharedString::from(self.preferences.language.clone());
        self.language.update(cx, |state, cx| {
            let choices = std::iter::once(("", tr("Default system")))
                .chain(
                    locale::LANGUAGES
                        .iter()
                        .map(|language| (language.code, language.name)),
                )
                .map(|(code, name)| FormChoice {
                    value: code.into(),
                    label: name.into(),
                })
                .collect::<Vec<_>>();
            state.set_items(SearchableVec::new(choices), window, cx);
            state.set_selected_value(&selected, window, cx);
        });
    }

    pub(super) fn can_save(&self) -> bool {
        self.store.is_some()
    }

    /// Draws the app with the saved zoom and theme.
    pub(super) fn apply(&self, window: &mut Window, cx: &mut App) {
        let dark = match self.preferences.theme {
            ThemeChoice::Light => false,
            ThemeChoice::Dark => true,
            ThemeChoice::System => matches!(
                window.appearance(),
                gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
            ),
        };
        harbor_vault::look::set(self.preferences.scale(), dark);
        design::apply_theme(cx);
        #[cfg(target_os = "windows")]
        if let Err(error) =
            harbor_vault::window_placement::native_handle(window).and_then(|handle| {
                harbor_vault::window_placement::darken_title_bar(handle as usize, dark)
            })
        {
            diagnostics::record(Level::Error, "window", &format!("{error:#}"));
        }
        window.refresh();
    }

    #[cfg(target_os = "windows")]
    pub(super) fn apply_window_order(&self, window: &Window, cx: &mut App) {
        let on = self.preferences.always_on_top;
        let handle = harbor_vault::window_placement::native_handle(window).map(|it| it as usize);
        // Reordering the window sends it messages, which must not arrive while it is updated.
        cx.spawn(async move |_| {
            if let Err(error) =
                handle.and_then(|handle| harbor_vault::window_placement::keep_on_top(handle, on))
            {
                diagnostics::record(Level::Error, "window", &format!("{error:#}"));
            }
        })
        .detach();
    }
}

impl VaultUi {
    pub(super) fn change_appearance(
        &mut self,
        change: impl FnOnce(&mut Preferences),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut preferences = self.appearance.preferences.clone();
        change(&mut preferences);
        let saved = self
            .appearance
            .store
            .as_ref()
            .context("Appearance preference is unavailable")
            .and_then(|store| store.save(&preferences));
        match saved {
            Ok(()) => {
                #[cfg(target_os = "windows")]
                let reorder =
                    preferences.always_on_top != self.appearance.preferences.always_on_top;
                self.appearance.preferences = preferences;
                self.appearance.error.clear();
                self.appearance.apply(window, cx);
                #[cfg(target_os = "windows")]
                if reorder {
                    self.appearance.apply_window_order(window, cx);
                }
            }
            Err(error) => {
                self.appearance.error = format!("Appearance preference was not saved: {error:#}");
                // A shortcut can fail on any page.
                self.error.clone_from(&self.appearance.error);
            }
        }
        cx.notify();
    }

    /// Zooms by one step, or back to 100%.
    pub(super) fn change_zoom(
        &mut self,
        by: Option<i8>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let zoom = by.map_or(0, |by| self.appearance.preferences.zoom + by);
        if Preferences::ZOOM_STEPS.contains(&zoom) {
            self.change_appearance(|saved| saved.zoom = zoom, window, cx);
        }
    }

    pub(super) fn appearance_error(&self) -> Option<gpui::Div> {
        (!self.appearance.error.is_empty()).then(|| {
            div()
                .text_size(px(design::FONT_BODY))
                .text_color(rgb(design::BODY))
                .child(tr_message(&self.appearance.error))
        })
    }

    pub(super) fn appearance_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let preferences = &self.appearance.preferences;
        let steps = Preferences::ZOOM_STEPS;
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_3))
            .child(
                div()
                    .text_size(px(design::FONT_SECTION))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(tr("Appearance")),
            )
            .child(field_label(tr("Language")))
            .child(select_input(&self.appearance.language).w_full())
            .child(
                div()
                    .text_size(px(design::FONT_CAPTION))
                    .text_color(rgb(MUTED))
                    .child(tr("Change the language used by the application. Restart is required.")),
            )
            .child(field_label(tr("Theme")))
            .children(
                [
                    ("theme-system", ThemeChoice::System, tr("Default system")),
                    ("theme-light", ThemeChoice::Light, tr("Light")),
                    ("theme-dark", ThemeChoice::Dark, tr("Dark")),
                ]
                .map(|(id, theme, label)| {
                    Radio::new(id)
                        .label(label)
                        .checked(preferences.theme == theme)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.change_appearance(|saved| saved.theme = theme, window, cx)
                        }))
                }),
            )
            .child(field_label(tr("Zoom")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(design::SPACE_2))
                    .child(
                        action("zoom-out", "−")
                            .tooltip(tr("Zoom out"))
                            .disabled(preferences.zoom == *steps.start())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.change_zoom(Some(-1), window, cx)
                            })),
                    )
                    .child(format!("{:.0}%", preferences.scale() * 100.))
                    .child(
                        action("zoom-in", "+")
                            .tooltip(tr("Zoom in"))
                            .disabled(preferences.zoom == *steps.end())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.change_zoom(Some(1), window, cx)
                            })),
                    )
                    .child(
                        action("zoom-reset", tr("Reset zoom"))
                            .disabled(preferences.zoom == 0)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.change_zoom(None, window, cx)
                            })),
                    ),
            )
            .when(cfg!(target_os = "windows"), |view| {
                view.child(
                    Checkbox::new("always-on-top")
                        .h(px(32.))
                        .items_center()
                        .label(tr("Always on top"))
                        .checked(preferences.always_on_top)
                        .on_click(cx.listener(|this, checked: &bool, window, cx| {
                            let on = *checked;
                            this.change_appearance(|saved| saved.always_on_top = on, window, cx)
                        })),
                )
            })
            .child(
                Checkbox::new("website-icons")
                    .h(px(32.))
                    .items_center()
                    .label(tr("Show website icons"))
                    .checked(preferences.website_icons)
                    .on_click(cx.listener(|this, checked: &bool, window, cx| {
                        let on = *checked;
                        this.change_appearance(|saved| saved.website_icons = on, window, cx)
                    })),
            )
            .child(
                div()
                    .text_size(px(design::FONT_CAPTION))
                    .text_color(rgb(MUTED))
                    .child(tr("Icons come from the icon service of your server, which sees the website names of your logins. Local vaults never use it.")),
            )
            .children(self.appearance_error())
    }
}
