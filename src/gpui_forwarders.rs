//! Email forwarding aliases and the organization generator policy, for both generators.
use super::*;
use harbor_vault::forwarders::{self, Service, Settings};
use harbor_vault::locale::tr;
use harbor_vault::trf;

/// One request to a forwarding service. Every request creates a real alias there.
struct Request {
    receiver: Receiver<Result<Zeroizing<String>>>,
    generation: u64,
    account: ActiveAccount,
}

pub(super) struct ForwarderUi {
    saved: forwarders::Saved,
    service: Entity<SelectState<Vec<FormChoice>>>,
    token: Entity<InputState>,
    domain: Entity<InputState>,
    base_url: Entity<InputState>,
    website_prefix: bool,
    /// The exact base URL the user confirmed although it is local or private.
    trusted_url: String,
    request: Option<Request>,
    /// Advances whenever a pending alias no longer belongs on screen.
    pub(super) generation: u64,
    load_error: String,
    _subscription: Subscription,
}

fn service_of(value: &str) -> Service {
    Service::ALL
        .into_iter()
        .find(|service| service.name() == value)
        .unwrap_or(Service::AddyIo)
}

impl ForwarderUi {
    pub(super) fn new(window: &mut Window, cx: &mut Context<VaultUi>) -> Self {
        let service = cx.new(|cx| {
            let choices = Service::ALL
                .into_iter()
                .map(|service| FormChoice {
                    value: service.name().into(),
                    label: service.name().into(),
                })
                .collect::<Vec<_>>();
            let mut state = SelectState::new(choices, None, window, cx);
            state.set_selected_value(&SharedString::from(Service::AddyIo.name()), window, cx);
            state
        });
        let subscription = cx.subscribe_in(&service, window, |this, _, event, window, cx| {
            if matches!(event, gpui_component::select::SelectEvent::Confirm(Some(_))) {
                this.show_forwarder_service(window, cx);
                this.save_forwarder_service(cx);
                this.regenerate(window, cx);
            }
        });
        Self {
            saved: Default::default(),
            service,
            token: input(window, cx, tr("API token"), true),
            domain: input(window, cx, tr("Domain name"), false),
            base_url: input(window, cx, tr("Self-hosted server URL (optional)"), false),
            website_prefix: false,
            trusted_url: String::new(),
            request: None,
            generation: 0,
            load_error: String::new(),
            _subscription: subscription,
        }
    }

    pub(super) fn busy(&self) -> bool {
        self.request.is_some()
    }

    fn selected(&self, cx: &App) -> Service {
        self.service
            .read(cx)
            .selected_value()
            .map_or(Service::AddyIo, |value| service_of(value))
    }
}

impl VaultUi {
    pub(super) fn forwarder_selected(&self, cx: &App) -> bool {
        self.generator.mode == GeneratorMode::Username
            && self
                .generator
                .username_type
                .read(cx)
                .selected_value()
                .is_some_and(|value| value.as_ref() == "forwarder")
    }

    /// Reads the newly opened account's service settings.
    pub(super) fn load_forwarder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.forwarder = ForwarderUi::new(window, cx);
        let Some(backend) = &self.backend else {
            return;
        };
        match backend.forwarder_settings() {
            Ok(saved) => {
                if let Some(service) = saved.selected {
                    self.forwarder.service.update(cx, |state, cx| {
                        state.set_selected_value(&SharedString::from(service.name()), window, cx)
                    });
                }
                self.forwarder.saved = saved;
            }
            Err(error) => {
                self.forwarder.load_error =
                    format!("Forwarder settings could not be loaded: {error:#}");
            }
        }
        self.show_forwarder_service(window, cx);
    }

    fn show_forwarder_service(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let service = self.forwarder.selected(cx);
        let settings = self
            .forwarder
            .saved
            .services
            .get(&service)
            .cloned()
            .unwrap_or_default();
        self.forwarder.generation = self.forwarder.generation.wrapping_add(1);
        self.forwarder.token.update(cx, |state, cx| {
            state.set_value(settings.token.to_string(), window, cx)
        });
        self.forwarder.domain.update(cx, |state, cx| {
            state.set_value(settings.domain.clone(), window, cx)
        });
        self.forwarder.base_url.update(cx, |state, cx| {
            state.set_value(settings.base_url.clone(), window, cx)
        });
        self.forwarder.website_prefix = settings.website_prefix;
        self.forwarder.trusted_url = settings.allow_unsafe_url_for;
    }

    /// Remembers the chosen service without waiting for its first alias.
    fn save_forwarder_service(&mut self, cx: &App) {
        let mut saved = self.forwarder.saved.clone();
        saved.selected = Some(self.forwarder.selected(cx));
        let Some(backend) = &self.backend else {
            return;
        };
        match backend.save_forwarder_settings(&saved) {
            Ok(()) => self.forwarder.saved = saved,
            Err(error) => {
                self.forwarder.load_error = format!("Forwarder settings were not saved: {error:#}")
            }
        }
    }

    /// Saves the service settings, then asks the service for a new alias on a worker.
    pub(super) fn request_alias(&mut self, cx: &mut Context<Self>) {
        if !self.opened || self.job.is_some() || self.forwarder.busy() {
            return;
        }
        let service = self.forwarder.selected(cx);
        let base_url = self.forwarder.base_url.read(cx).value().trim().to_owned();
        let settings = Settings {
            token: Zeroizing::new(self.forwarder.token.read(cx).value().trim().to_owned()),
            domain: self.forwarder.domain.read(cx).value().trim().to_owned(),
            allow_unsafe_url_for: if self.forwarder.trusted_url == base_url {
                base_url.clone()
            } else {
                String::new()
            },
            base_url,
            website_prefix: self.forwarder.website_prefix,
        };
        let website = self
            .generator_draft
            .as_ref()
            .map(|draft| draft.website.clone())
            .filter(|website| !website.is_empty());
        let mut saved = self.forwarder.saved.clone();
        saved.selected = Some(service);
        saved.services.insert(service, settings.clone());
        self.generated = Zeroizing::new(String::new());
        self.generator_error.clear();
        let account = (|| -> Result<ActiveAccount> {
            let backend = self.backend.as_ref().context("Vault is unavailable")?;
            backend.save_forwarder_settings(&saved)?;
            backend.active_account()
        })();
        match account {
            Ok(account) => {
                self.forwarder.saved = saved;
                self.forwarder.load_error.clear();
                let (sender, receiver) = mpsc::channel();
                std::thread::spawn(move || {
                    // A closed or locked view no longer needs the alias.
                    let _ =
                        sender.send(forwarders::generate(service, &settings, website.as_deref()));
                });
                self.forwarder.request = Some(Request {
                    receiver,
                    generation: self.forwarder.generation,
                    account,
                });
            }
            Err(error) => {
                self.generator_error = format!("Forwarder settings were not saved: {error:#}")
            }
        }
        cx.notify();
    }

    pub(super) fn poll_forwarder(&mut self, cx: &mut Context<Self>) {
        // History needs the backend, which a running worker holds.
        if self.job.is_some() {
            return;
        }
        let Some(request) = &self.forwarder.request else {
            return;
        };
        let result = match request.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err(anyhow::anyhow!("The request worker stopped unexpectedly"))
            }
        };
        let request = self
            .forwarder
            .request
            .take()
            .expect("request remains present while receiving its result");
        let Some(backend) = &self.backend else {
            return;
        };
        if backend.active_account().ok() != Some(request.account) {
            return;
        }
        let current =
            request.generation == self.forwarder.generation && self.forwarder_selected(cx);
        match result {
            Ok(value) => {
                // The alias now exists at the service, so keep it even if the view moved on.
                let tracked = generator_history::Entry::new(
                    &value,
                    generator_history::Category::Email,
                    chrono::Utc::now().timestamp_millis(),
                    None,
                )
                .and_then(|entry| {
                    self.backend
                        .as_ref()
                        .context("Vault is unavailable")?
                        .track_generated(entry)
                });
                self.generator_history_error = match tracked {
                    Ok(()) => String::new(),
                    Err(error) => {
                        format!("Alias was created, but history could not be saved: {error:#}")
                    }
                };
                if current {
                    self.generated = value;
                }
            }
            Err(error) if current => self.generator_error = format!("{error:#}"),
            Err(_) => {}
        }
        cx.notify();
    }

    pub(super) fn forwarder_fields(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let forwarder = &self.forwarder;
        let service = forwarder.selected(cx);
        let busy = forwarder.busy();
        let base_url = forwarder.base_url.read(cx).value().trim().to_owned();
        let trusted = !base_url.is_empty() && forwarder.trusted_url == base_url;
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_2))
            .child(field_label(tr("Service")))
            .child(select_input(&forwarder.service).w_full().disabled(busy))
            .child(field(tr("API token"), &forwarder.token, busy))
            .when(service.needs_domain(), |el| {
                el.child(field(tr("Domain name"), &forwarder.domain, busy))
            })
            .when(service.self_hosted(), |el| {
                el.child(field(
                    tr("Self-hosted server URL (optional)"),
                    &forwarder.base_url,
                    busy,
                ))
                .when(!base_url.is_empty(), |el| {
                    el.child(
                        Checkbox::new("trust-forwarder-url")
                            .min_h(px(32.))
                            .items_center()
                            .label(tr("Allow this URL even if it is local or private; my API token will be sent there"))
                            .checked(trusted)
                            .disabled(busy)
                            .on_click(cx.listener(|this, checked, _, cx| {
                                this.forwarder.trusted_url = if *checked {
                                    this.forwarder.base_url.read(cx).value().trim().to_owned()
                                } else {
                                    String::new()
                                };
                                cx.notify();
                            })),
                    )
                })
            })
            .when(service == Service::Fastmail, |el| {
                el.child(
                    Checkbox::new("forwarder-website-prefix")
                        .min_h(px(32.))
                        .items_center()
                        .label(tr("Start the address with the website name"))
                        .checked(forwarder.website_prefix)
                        .disabled(busy)
                        .on_click(cx.listener(|this, checked, _, cx| {
                            this.forwarder.website_prefix = *checked;
                            cx.notify();
                        })),
                )
            })
            .child(
                div()
                    .text_size(px(design::FONT_BODY))
                    .text_color(rgb(MUTED))
                    .child(if busy {
                        tr("Asking the service for a new alias…")
                    } else {
                        tr("Each Generate creates a new alias at the service.")
                    }),
            )
            .when(!forwarder.load_error.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .child(forwarder.load_error.clone()),
                )
            })
    }

    /// Reloads the organization's requirements, which can change with any Sync.
    pub(super) fn refresh_generator_policy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(backend) = &self.backend else {
            return;
        };
        let (policy, error) = match backend.generator_policy() {
            Ok(policy) => (policy, String::new()),
            Err(error) => (
                Default::default(),
                trf!("Organization generator requirements are unreadable: {error:#}"),
            ),
        };
        if policy == self.generator_policy && error == self.generator_policy_error {
            return;
        }
        self.generator_policy = policy;
        self.generator_policy_error = error;
        self.show_generator_policy(window, cx);
        if self.page == "Generator" || self.generator_draft.is_some() {
            self.regenerate(window, cx);
        }
    }

    /// Raises the shown options to the organization's minimums.
    pub(super) fn show_generator_policy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let policy = self.generator_policy;
        if policy == Default::default() {
            return;
        }
        let password = policy.password_locks();
        let words = policy.passphrase_locks();
        for (state, minimum) in [
            (&self.generator.length, password.min_length),
            (&self.generator.min_numbers, password.min_numbers),
            (&self.generator.min_special, password.min_special),
            (&self.generator.words, words.min_words),
        ] {
            let value = state.read(cx).value().parse::<usize>().unwrap_or(0);
            if value < minimum {
                state.update(cx, |state, cx| {
                    state.set_value(minimum.to_string(), window, cx)
                });
            }
        }
        self.lock_generator_toggles();
    }

    pub(super) fn lock_generator_toggles(&mut self) {
        let password = self.generator_policy.password_locks();
        let words = self.generator_policy.passphrase_locks();
        self.generator.password.uppercase |= password.uppercase;
        self.generator.password.lowercase |= password.lowercase;
        self.generator.password.numbers |= password.numbers;
        self.generator.password.special |= password.special;
        self.generator.passphrase.capitalize |= words.capitalize;
        self.generator.passphrase.include_number |= words.include_number;
    }

    pub(super) fn generator_toggle_locked(&self, toggle: GeneratorToggle) -> bool {
        let password = self.generator_policy.password_locks();
        let words = self.generator_policy.passphrase_locks();
        match toggle {
            GeneratorToggle::Uppercase => password.uppercase,
            GeneratorToggle::Lowercase => password.lowercase,
            GeneratorToggle::Numbers => password.numbers,
            GeneratorToggle::Special => password.special,
            GeneratorToggle::Capitalize => words.capitalize,
            GeneratorToggle::IncludeNumber => words.include_number,
            GeneratorToggle::AvoidAmbiguous
            | GeneratorToggle::WordCapitalize
            | GeneratorToggle::WordIncludeNumber => false,
        }
    }

    /// The only password algorithm the organization allows, if it requires one.
    pub(super) fn required_generator_mode(&self) -> Option<GeneratorMode> {
        self.generator_policy.password_type.map(|kind| match kind {
            generator_preferences::PasswordType::Password => GeneratorMode::Password,
            generator_preferences::PasswordType::Passphrase => GeneratorMode::Passphrase,
        })
    }
}
