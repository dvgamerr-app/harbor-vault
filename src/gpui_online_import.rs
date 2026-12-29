//! Import straight from an account at another password manager.
use super::*;
use harbor_vault::{
    locale::tr,
    program_import::online::{self, Account, Download, Event, Kind, Prompt, Reply, Service},
    trf,
};
use std::sync::mpsc::Sender;

#[derive(Clone)]
struct Place(&'static str, &'static str);
impl SelectItem for Place {
    type Value = &'static str;
    fn title(&self) -> SharedString {
        tr(self.0).into()
    }
    fn value(&self) -> &Self::Value {
        &self.1
    }
}

pub(super) struct OnlineImport {
    email: Entity<InputState>,
    subdomain: Entity<InputState>,
    place: Entity<SelectState<Vec<Place>>>,
    shared: bool,
    /// The answer to the question on the screen.
    answer: Entity<InputState>,
    visible: bool,
    run: Option<Run>,
    _subscriptions: Vec<Subscription>,
}

struct Run {
    replies: Sender<Reply>,
    prompt: Option<Prompt>,
    /// Downloaded, but some items were left out: the person decides.
    download: Option<Download>,
    /// The download is accepted, and saved as soon as no other job uses the vault.
    save: bool,
    _events: Task<()>,
}

impl OnlineImport {
    pub(super) fn new(
        service: Option<Service>,
        window: &mut Window,
        cx: &mut Context<VaultUi>,
    ) -> Self {
        let email = input(window, cx, tr("Email address"), false);
        let subdomain = input(window, cx, "", false);
        // Personal accounts sign in at my.1password.com.
        subdomain.update(cx, |state, cx| state.set_value("my", window, cx));
        let answer = input(window, cx, "", true);
        let places: Vec<_> = service
            .map_or(&[][..], Service::places)
            .iter()
            .map(|(label, address)| Place(label, address))
            .collect();
        let first = (!places.is_empty()).then(gpui_component::IndexPath::default);
        let subscriptions = [&email, &subdomain, &answer]
            .into_iter()
            .map(|field| {
                cx.subscribe_in(field, window, |this, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.submit_transfer(window, cx),
                    InputEvent::Change if this.job.is_none() => {
                        this.error.clear();
                        cx.notify();
                    }
                    _ => {}
                })
            })
            .collect();
        Self {
            email,
            subdomain,
            place: cx.new(|cx| SelectState::new(places, first, window, cx)),
            shared: false,
            answer,
            visible: false,
            run: None,
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn running(&self) -> bool {
        self.run.is_some()
    }
}

impl VaultUi {
    /// Starts the import, or sends the answer to its question.
    pub(super) fn submit_online_import(
        &mut self,
        service: Service,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(run) = &self.online_import.run {
            let answers = run.prompt.as_ref().is_some_and(|prompt| {
                matches!(prompt.kind, Kind::Password | Kind::SecretKey | Kind::Code)
            });
            let text = Zeroizing::new(self.online_import.answer.read(cx).value().to_string());
            if answers && !text.trim().is_empty() {
                self.online_import
                    .answer
                    .update(cx, |state, cx| state.set_value("", window, cx));
                self.reply_online_import(Reply::Text(text), cx);
            }
            return;
        }
        let form = &self.online_import;
        let account = Account {
            service,
            email: form.email.read(cx).value().trim().to_owned(),
            place: form
                .place
                .read(cx)
                .selected_value()
                .copied()
                .unwrap_or_default(),
            subdomain: form.subdomain.read(cx).value().to_string(),
            shared: form.shared,
            device: match harbor_vault::server::device_id() {
                Ok(device) => device,
                Err(error) => {
                    self.error = format!("{error:#}");
                    cx.notify();
                    return;
                }
            },
        };
        self.error.clear();
        self.status.clear();
        match online::start(account) {
            Ok((mut events, replies)) => {
                let task = cx.spawn_in(window, async move |weak, cx| {
                    while let Some(event) = events.recv().await {
                        let shown = weak.update_in(cx, |this, window, cx| {
                            this.online_import_event(event, window, cx);
                        });
                        if shown.is_err() {
                            return;
                        }
                    }
                });
                self.online_import.run = Some(Run {
                    replies,
                    prompt: None,
                    download: None,
                    save: false,
                    _events: task,
                });
            }
            Err(error) => self.error = format!("{error:#}"),
        }
        cx.notify();
    }

    fn reply_online_import(&mut self, reply: Reply, cx: &mut Context<Self>) {
        if let Some(run) = &mut self.online_import.run {
            run.prompt = None;
            // A thread that ended reports why through its last event.
            let _ = run.replies.send(reply);
        }
        cx.notify();
    }

    fn online_import_event(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = &mut self.online_import.run else {
            return;
        };
        match event {
            Event::Busy => run.prompt = None,
            Event::Open(page) => {
                if page.starts_with("https://") {
                    cx.open_url(&page);
                }
            }
            Event::Ask(prompt) => {
                let masked = matches!(prompt.kind, Kind::Password | Kind::SecretKey);
                let typed = masked || matches!(prompt.kind, Kind::Code);
                run.prompt = Some(prompt);
                self.online_import.visible = !masked;
                self.online_import.answer.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                    state.set_masked(masked, window, cx);
                    if typed {
                        state.focus(window, cx);
                    }
                });
            }
            Event::Done(Ok(download)) => {
                run.prompt = None;
                run.save = download.skipped.is_empty();
                run.download = Some(download);
            }
            Event::Done(Err(error)) => {
                self.online_import.run = None;
                self.error = format!("{error:#}");
            }
        }
        cx.notify();
    }

    /// Saves an accepted download; a background sync can hold the vault when it arrives.
    pub(super) fn poll_online_import(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some() || self.backend.is_none() {
            return;
        }
        let Some(download) = self
            .online_import
            .run
            .take_if(|run| run.save)
            .and_then(|run| run.download)
        else {
            return;
        };
        let control = std::sync::Arc::new(vault_transfer::TransferControl::default());
        let worker = control.clone();
        self.start_job_result(
            JobKind::Import,
            Some(control),
            move |backend| {
                backend
                    .import_json_controlled(&download.document, &worker)
                    .map(Some)
            },
            cx,
        );
    }

    /// The form of a service, or what its running import asks.
    pub(super) fn online_import_view(
        &self,
        service: Service,
        busy: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let column = div().flex().flex_col().gap(px(design::SPACE_4));
        let muted = || {
            div()
                .text_size(px(design::FONT_BODY))
                .text_color(rgb(MUTED))
        };
        let form = &self.online_import;
        let Some(run) = &form.run else {
            let one_password = service == Service::OnePassword;
            let place = (!service.places().is_empty()).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_2))
                    .child(field_label(tr(if one_password {
                        "Domain"
                    } else {
                        "Server region"
                    })))
                    .child(select_input(&form.place).w_full().disabled(busy))
            });
            let subdomain = one_password.then(|| {
                field_with_input(
                    tr("First part of the sign-in address"),
                    &form.subdomain,
                    text_input(&form.subdomain).disabled(busy),
                )
            });
            return column
                .child(field_with_input(
                    tr("Email address"),
                    &form.email,
                    text_input(&form.email).disabled(busy),
                ))
                .children(subdomain)
                .children(place)
                .when(service == Service::LastPass, |el| {
                    el.child(
                        Checkbox::new("online-import-shared")
.child(div().whitespace_nowrap().child(tr("Include shared folders")))
                            .checked(form.shared)
                            .disabled(busy)
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.online_import.shared = *checked;
                                cx.notify();
                            })),
                    )
                })
                .child(muted().child(trf!(
                    "Harbor Vault signs in to {} and decrypts your items on this computer. Your password for it is not saved. Import adds new items, so repeating it can create duplicates.",
                    service.name()
                )))
                .into_any_element();
        };
        let cancel = |label: &'static str| {
            action("cancel-online-import", tr(label))
                .on_click(cx.listener(|this, _, window, cx| this.cancel_transfer(window, cx)))
        };
        let buttons = div().flex().flex_wrap().gap(px(design::SPACE_2));
        if let Some(download) = run.download.as_ref().filter(|_| !run.save) {
            const SHOWN: usize = 20;
            let hidden = download.skipped.len().saturating_sub(SHOWN);
            return column
                .child(trf!(
                    "{} items cannot be imported. Files and items that this app cannot open stay in {}.",
                    download.skipped.len(),
                    service.name()
                ))
                .child(
                    muted()
                        .children(download.skipped.iter().take(SHOWN).map(|name| {
                            div().overflow_hidden().text_ellipsis().child(name.clone())
                        }))
                        .when(hidden > 0, |el| el.child(trf!("and {} more", hidden))),
                )
                .child(
                    buttons
                        .child(primary_action("continue-online-import", tr("Import the rest")).on_click(
                            cx.listener(|this, _, _, cx| {
                                if let Some(run) = &mut this.online_import.run {
                                    run.save = true;
                                    cx.notify();
                                }
                            }),
                        ))
                        .child(cancel("Cancel")),
                )
                .into_any_element();
        }
        let Some(prompt) = &run.prompt else {
            return column
                .child(muted().child(trf!("Working with {}…", service.name())))
                .child(buttons.child(cancel("Cancel")))
                .into_any_element();
        };
        let label = match prompt.kind {
            Kind::Password => Some(tr("Password")),
            Kind::SecretKey => Some(tr("Secret Key")),
            Kind::Code => Some(tr("Verification code")),
            Kind::Choice(_) | Kind::Wait => None,
        };
        let rejected = prompt.rejected.then(|| {
            div().text_color(rgb(0xa13333)).child(tr(match prompt.kind {
                Kind::Password => {
                    "That is not correct. Check the email and password, and try again."
                }
                Kind::SecretKey => {
                    "That is not correct. Check the Secret Key and password, and try again."
                }
                _ => "That code did not work. Try again.",
            }))
        });
        let choices = match &prompt.kind {
            Kind::Choice(options) => options.as_slice(),
            _ => &[],
        };
        column
            .child(
                div()
                    .text_size(px(design::FONT_SECTION))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(tr(prompt.title)),
            )
            .child(div().child(tr(prompt.text)))
            .children(rejected)
            .children(label.map(|label| {
                let field = text_input(&form.answer);
                field_with_input(
                    label,
                    &form.answer,
                    if matches!(prompt.kind, Kind::Code) {
                        field
                    } else {
                        field.suffix(
                            visibility_button(
                                "online-import-visibility".into(),
                                form.visible,
                                false,
                                tr("Toggle visibility").into(),
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    let form = &mut this.online_import;
                                    form.visible = !form.visible;
                                    let masked = !form.visible;
                                    form.answer.update(cx, |state, cx| {
                                        state.set_masked(masked, window, cx)
                                    });
                                    cx.notify();
                                },
                            )),
                        )
                    },
                )
            }))
            .children(choices.iter().enumerate().map(|(index, name)| {
                action(format!("online-import-choice-{index}"), tr(name)).on_click(cx.listener(
                    move |this, _, _, cx| this.reply_online_import(Reply::Choice(index), cx),
                ))
            }))
            .child(
                buttons
                    .when(label.is_some(), |el| {
                        el.child(
                            primary_action("answer-online-import", tr("Continue")).on_click(
                                cx.listener(|this, _, window, cx| this.submit_transfer(window, cx)),
                            ),
                        )
                    })
                    .when(prompt.resend, |el| {
                        el.child(action("resend-online-import", tr("Send again")).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.reply_online_import(Reply::Resend, cx);
                            }),
                        ))
                    })
                    .when(prompt.other, |el| {
                        el.child(
                            action("other-online-import", tr("Try another method")).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.reply_online_import(Reply::Other, cx);
                                }),
                            ),
                        )
                    })
                    .child(cancel("Cancel")),
            )
            .into_any_element()
    }
}
