use super::*;
use chrono::TimeZone;
use std::io::Read;

fn choice(
    pairs: Vec<(&str, &str)>,
    selected: &str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<SelectState<Vec<FormChoice>>> {
    let choices = pairs
        .into_iter()
        .map(|(value, label)| FormChoice {
            value: SharedString::from(value.to_owned()),
            label: SharedString::from(label.to_owned()),
        })
        .collect::<Vec<_>>();
    cx.new(|cx| {
        let mut state = SelectState::new(choices, None, window, cx);
        state.set_selected_value(&SharedString::from(selected.to_owned()), window, cx);
        state
    })
}
fn selected(state: &Entity<SelectState<Vec<FormChoice>>>, cx: &App) -> String {
    state
        .read(cx)
        .selected_value()
        .map(|v| v.to_string())
        .unwrap_or_default()
}
fn access(value: send::Access) -> &'static str {
    match value {
        send::Access::None => "none",
        send::Access::Password => "password",
        send::Access::Email => "email",
    }
}
fn file_selection(paths: Vec<PathBuf>) -> Result<Selection> {
    ensure!(paths.len() == 1, "Choose one file");
    let path = paths.into_iter().next().context("Choose a file")?;
    ensure!(path.is_absolute(), "Choose an absolute file path");
    let metadata = std::fs::metadata(&path).context("Cannot inspect the selected file")?;
    ensure!(metadata.is_file(), "Choose a regular file");
    ensure!(
        metadata.len() <= server::MAX_SEND_FILE_BYTES as u64,
        "File Send exceeds 500 MiB"
    );
    let name = path
        .file_name()
        .and_then(|v| v.to_str())
        .context("The selected file name is unavailable")?
        .to_owned();
    Ok(Selection {
        path,
        name,
        size: metadata.len(),
        modified: metadata.modified()?,
    })
}
fn read_file(file: &Selection) -> Result<Zeroizing<Vec<u8>>> {
    let mut handle = std::fs::File::open(&file.path).context("Cannot open the selected file")?;
    let metadata = handle.metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() == file.size && metadata.modified()? == file.modified,
        "The selected file changed; choose it again"
    );
    let mut bytes = Zeroizing::new(Vec::new());
    (&mut handle)
        .take(server::MAX_SEND_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 == file.size && bytes.len() <= server::MAX_SEND_FILE_BYTES,
        "The selected file changed or exceeds 500 MiB"
    );
    let after = handle.metadata()?;
    ensure!(
        after.len() == file.size && after.modified()? == file.modified,
        "The selected file changed while it was being read"
    );
    Ok(bytes)
}
fn date(form: &Form, cx: &App) -> Result<chrono::DateTime<chrono::Utc>> {
    let preset = selected(&form.date, cx);
    if let Some(hours) = preset.strip_prefix("h:") {
        return chrono::Utc::now()
            .checked_add_signed(chrono::Duration::hours(hours.parse::<i64>()?))
            .context("Invalid deletion duration");
    }
    let value = form.fields[6].read(cx).value();
    if form.id.is_some() && value.as_ref() == form.baseline[6].as_str() {
        return Ok(form.deletion);
    }
    let value = chrono::NaiveDateTime::parse_from_str(value.trim(), "%Y-%m-%d %H:%M")
        .context("Enter a local date and time as YYYY-MM-DD HH:mm")?;
    Ok(chrono::Local
        .from_local_datetime(&value)
        .single()
        .context("Choose an unambiguous local date and time")?
        .with_timezone(&chrono::Utc))
}

impl VaultUi {
    pub(super) fn open_send_form(
        &mut self,
        id: Option<String>,
        kind: u8,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = (|| -> Result<Form> {
            ensure!(
                self.opened
                    && self.page == "Send"
                    && self.job.is_none()
                    && !self.send.confirming
                    && !self.send.dirty(cx),
                "Save or discard the current Send edits first"
            );
            let backend = self
                .backend
                .as_ref()
                .context("Wait for the current operation")?;
            let policy = backend.send_policy_options()?;
            let premium = backend.has_archive_entitlement();
            let existing = id.as_deref().map(|id| backend.send_view(id)).transpose()?;
            let kind = existing
                .as_ref()
                .map(|v| match v.draft.content {
                    Content::Text { .. } => 0,
                    Content::File(_) => 1,
                    Content::Item(_) => 2,
                })
                .unwrap_or(kind);
            ensure!(kind != 2, "Vault item sharing is disabled");
            if id.is_none() {
                ensure!(!policy.disabled, "Your organization has disabled new Sends");
                ensure!(kind < 2, "Choose Text or File Send");
                ensure!(kind != 1 || premium, "File Sends require Premium");
                ensure!(
                    policy.allowed_types.contains(&if kind == 0 {
                        harbor_vault::send_policy::Kind::Text
                    } else {
                        harbor_vault::send_policy::Kind::File
                    }),
                    "This Send type is disabled by policy"
                );
            }
            let account = backend.active_account()?;
            let generation = self.send.generation.wrapping_add(1);
            let original_auth =
                existing
                    .as_ref()
                    .map(|v| v.access)
                    .unwrap_or(match policy.authentication {
                        harbor_vault::send_policy::Authentication::Email => send::Access::Email,
                        harbor_vault::send_policy::Authentication::Password => {
                            send::Access::Password
                        }
                        _ => send::Access::None,
                    });
            let initial_auth: SharedString = access(original_auth).into();
            let authentication = [
                ("none", "Anyone with the link"),
                ("password", "Password"),
                ("email", "Specific people"),
            ]
            .into_iter()
            .filter(|(value, _)| {
                (kind != 2 || *value == "email")
                    && (*value != "email" || premium)
                    && (*value == access(original_auth)
                        || policy.authentication == harbor_vault::send_policy::Authentication::Any
                        || matches!(
                            (policy.authentication, *value),
                            (harbor_vault::send_policy::Authentication::Email, "email")
                                | (
                                    harbor_vault::send_policy::Authentication::Password,
                                    "password"
                                )
                        ))
            })
            .collect();
            let auth = choice(authentication, &initial_auth, window, cx);
            let deletion = existing
                .as_ref()
                .map(|v| v.draft.deletion_date)
                .unwrap_or_else(|| chrono::Utc::now() + chrono::Duration::days(7));
            let mut presets = vec![
                ("h:1", "1 hour"),
                ("h:24", "1 day"),
                ("h:48", "2 days"),
                ("h:72", "3 days"),
                ("h:168", "7 days"),
                ("h:720", "30 days"),
                ("custom", "Custom date and time"),
            ];
            let policy_key = policy.deletion_hours.map(|hours| format!("h:{hours}"));
            let policy_label = policy
                .deletion_hours
                .map(|hours| format!("Policy: {hours} hours"));
            if let (Some(key), Some(label)) = (&policy_key, &policy_label)
                && !presets.iter().any(|(value, _)| *value == key)
            {
                presets.push((key, label));
            }
            let initial_date: SharedString = if existing.is_some() {
                "custom".into()
            } else {
                policy_key.as_deref().unwrap_or("h:168").to_owned().into()
            };
            let date = choice(presets, &initial_date, window, cx);
            let text = existing
                .as_ref()
                .map(|v| match &v.draft.content {
                    Content::Text { text, .. } => text.as_ref().map(|v| v.as_str()).unwrap_or(""),
                    Content::File(file) => file.name.as_str(),
                    _ => "",
                })
                .unwrap_or("");
            let name = existing
                .as_ref()
                .map(|v| v.draft.name.as_str())
                .unwrap_or("");
            let notes = existing
                .as_ref()
                .and_then(|v| v.draft.notes.as_ref())
                .map(|v| v.as_str())
                .unwrap_or("");
            let count = existing
                .as_ref()
                .and_then(|v| v.draft.max_access_count)
                .map(|v| v.to_string())
                .unwrap_or_default();
            let emails = existing
                .as_ref()
                .map(|v| v.emails.join(", "))
                .unwrap_or_default();
            let password_present = existing.as_ref().is_some_and(|v| v.has_password);
            let formatted = deletion
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string();
            let baseline = [
                name,
                text,
                notes,
                &count,
                &emails,
                if password_present { "************" } else { "" },
                &formatted,
            ]
            .into_iter()
            .map(|v| Zeroizing::new(v.to_owned()))
            .collect::<Vec<_>>();
            let fields = baseline
                .iter()
                .enumerate()
                .map(|(index, value)| {
                    cx.new(|cx| {
                        let mut state = InputState::new(window, cx).masked(index == 5);
                        if index == 1 || index == 2 {
                            state = state.auto_grow(4, 7);
                        }
                        state.set_value(value.to_string(), window, cx);
                        state
                    })
                })
                .collect::<Vec<_>>();
            let mut subscriptions = fields
                .iter()
                .map(|field| {
                    cx.subscribe(field, |this, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            this.last_input = Instant::now();
                            cx.notify();
                        }
                    })
                })
                .collect::<Vec<_>>();
            for state in [&auth, &date] {
                subscriptions.push(cx.observe(state, |_, _, cx| cx.notify()));
            }
            let flags = existing
                .as_ref()
                .map(|view| {
                    [
                        matches!(&view.draft.content, Content::Text { hidden: true, .. }),
                        view.draft.disabled,
                        view.draft.hide_email,
                    ]
                })
                .unwrap_or([false; 3]);
            Ok(Form {
                target: Target {
                    account,
                    generation,
                },
                id,
                revision: existing.as_ref().map(|v| v.revision_date),
                kind,
                editing: existing.is_none(),
                fields,
                baseline,
                auth,
                date,
                initial_auth,
                initial_date,
                initial_flags: flags,
                flags,
                password_present,
                password_visible: false,
                file: None,
                deletion,
                accesses: existing.as_ref().map(|v| v.access_count).unwrap_or(0),
                _subscriptions: subscriptions,
                focus: cx.focus_handle(),
            })
        })();
        match result {
            Ok(form) => {
                self.send.generation = form.target.generation;
                self.send.form = Some(form);
                if let Some(form) = &self.send.form {
                    if form.editing {
                        form.fields[0].update(cx, |state, cx| state.focus(window, cx));
                    } else {
                        form.focus.focus(window);
                    }
                }
            }
            Err(error) => self.error = format!("{error:#}"),
        };
        cx.notify();
    }
    pub(super) fn close_send_form_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = self.send.form.take() {
            for field in form.fields {
                field.update(cx, |state, cx| state.set_value("", window, cx));
            }
        }
        self.send.generation = self.send.generation.wrapping_add(1);
        self.send.picker = None;
        self.send.confirming = false;
    }
    pub(in super::super) fn cancel_send_form(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(job) = &self.job {
            if matches!(
                job.kind,
                JobKind::SaveSend
                    | JobKind::FileSend
                    | JobKind::DeleteSend
                    | JobKind::RemoveSendAuth
            ) {
                if let Some(control) = &job.transfer {
                    if control.cancel() {
                        self.status = "Cancelling Send; waiting for upload and cleanup.".into();
                    } else {
                        self.error = "Wait for the committed Send operation to finish.".into();
                    }
                }
                cx.notify();
            }
            return;
        }
        if !self.send.dirty(cx) {
            self.close_send_form_now(window, cx);
            cx.notify();
            return;
        }
        let generation = self.send.generation;
        let owner = cx.entity().downgrade();
        self.send.confirming = true;
        window.open_dialog(cx, move |dialog, _, _| {
            let accept = owner.clone();
            let decline = owner.clone();
            dialog
                .title("Discard unsaved Send changes?")
                .confirm()
                .button_props(
                    DialogButtonProps::default()
                        .ok_text("Discard")
                        .cancel_text("Keep editing"),
                )
                .child("Your changes have not been saved.")
                .on_ok(move |_, window, cx| {
                    let _ = accept.update(cx, |this, cx| {
                        if this.send.generation == generation {
                            this.close_send_form_now(window, cx);
                            cx.notify();
                        }
                    });
                    true
                })
                .on_cancel(move |_, _, cx| {
                    let _ = decline.update(cx, |this, cx| {
                        if this.send.generation == generation {
                            this.send.confirming = false;
                            cx.notify();
                        }
                    });
                    true
                })
        });
    }
    fn choose_send_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.send.form else {
            return;
        };
        if !form.editing
            || form.kind != 1
            || form.id.is_some()
            || self.send.picker.is_some()
            || self.send_target(&form.target).is_err()
        {
            return;
        }
        let target = form.target.clone();
        let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose a file to Send".into()),
        });
        let executor = cx.background_executor().clone();
        self.send.picker = Some(cx.spawn_in(window, async move |weak, cx| {
            let result = match receiver
                .await
                .context("File picker closed unexpectedly")
                .and_then(|result| result)
            {
                Ok(Some(paths)) => executor
                    .spawn(async move { file_selection(paths) })
                    .await
                    .map(Some),
                Ok(None) => Ok(None),
                Err(error) => Err(error),
            };
            let _ = weak.update_in(cx, move |this, window, cx| {
                if this.send.generation != target.generation {
                    return;
                }
                this.send.picker = None;
                if this.send_target(&target).is_err() {
                    return;
                }
                match result {
                    Ok(Some(file)) => {
                        if let Some(form) = &mut this.send.form {
                            if form.fields[0].read(cx).value().is_empty() {
                                form.fields[0].update(cx, |state, cx| {
                                    state.set_value(file.name.clone(), window, cx)
                                });
                            }
                            form.file = Some(file);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => this.error = format!("{error:#}"),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }
    pub(in super::super) fn submit_send_form(&mut self, cx: &mut Context<Self>) {
        let data = (|| -> Result<_> {
            let form = self.send.form.as_ref().context("Open a Send form first")?;
            ensure!(
                form.editing && !self.send.confirming && self.send.picker.is_none(),
                "Finish the current dialog first"
            );
            let backend = self.send_target(&form.target)?;
            let current = form
                .id
                .as_deref()
                .map(|id| backend.send_view(id))
                .transpose()?;
            ensure!(
                current.as_ref().map(|v| v.revision_date) == form.revision,
                "This Send changed; reopen it before saving"
            );
            let value =
                |index: usize| Zeroizing::new(form.fields[index].read(cx).value().to_string());
            let content = if form.kind == 0 {
                let text = value(1);
                ensure!(!text.is_empty(), "Enter the text to share");
                Content::Text {
                    text: Some(text),
                    hidden: form.flags[0],
                }
            } else if let Some(current) = current {
                current.draft.content
            } else {
                let file = form.file.as_ref().context("Choose a file to Send")?;
                Content::File(send::File {
                    id: None,
                    name: Zeroizing::new(file.name.clone()),
                    size: None,
                    size_name: None,
                })
            };
            let max = value(3);
            let max_access_count = if max.trim().is_empty() {
                None
            } else {
                Some(
                    max.trim()
                        .parse::<u32>()
                        .context("Enter a positive whole access count")?,
                )
            };
            let deletion_date = date(form, cx)?;
            let raw_emails = value(4);
            let auth = match selected(&form.auth, cx).as_str() {
                "none" => send::EditAuthentication::Set(send::Authentication::None),
                "password" if form.password_present => send::EditAuthentication::Preserve,
                "password" => {
                    send::EditAuthentication::Set(send::Authentication::Password(value(5)))
                }
                "email" => {
                    ensure!(
                        raw_emails.encode_utf16().count() < 2500,
                        "Recipient emails must be shorter than 2500 characters"
                    );
                    send::EditAuthentication::Set(send::Authentication::Emails(
                        raw_emails
                            .split(',')
                            .map(|s| s.trim_matches(harbor_vault::search::whitespace))
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned)
                            .collect(),
                    ))
                }
                _ => anyhow::bail!("Choose the recipient authentication method"),
            };
            Ok((
                form.target.account.clone(),
                form.id.clone(),
                send::Draft {
                    name: value(0),
                    notes: Some(value(2)),
                    content,
                    max_access_count,
                    disabled: form.flags[1],
                    hide_email: form.flags[2],
                    deletion_date,
                    expiration_date: Some(deletion_date),
                },
                auth,
                form.file.clone(),
            ))
        })();
        let (expected, id, draft, auth, file) = match data {
            Ok(data) => data,
            Err(error) => {
                self.error = format!("{error:#}");
                cx.notify();
                return;
            }
        };
        let file_create = id.is_none() && matches!(draft.content, Content::File(_));
        let control = std::sync::Arc::new(vault_transfer::TransferControl::default());
        let worker = control.clone();
        let (tx, rx) = mpsc::channel();
        self.send.pending = Some(rx);
        self.start_job_result(
            if file_create {
                JobKind::FileSend
            } else {
                JobKind::SaveSend
            },
            Some(control),
            move |backend| {
                ensure!(
                    backend.active_account()? == expected,
                    "The Send account changed"
                );
                let result = if let Some(id) = id {
                    backend.edit_send(&id, &draft, &auth, &worker)?
                } else {
                    let send::EditAuthentication::Set(auth) = auth else {
                        anyhow::bail!("New Sends require authentication input");
                    };
                    if file_create {
                        let bytes = read_file(&file.context("Choose a file to Send")?)?;
                        worker.check()?;
                        backend.create_file_send(&draft, &auth, &bytes, &worker)?
                    } else {
                        backend.create_text_send(&draft, &auth, &worker)?
                    }
                };
                let _ = tx.send(result);
                Ok(None)
            },
            cx,
        );
    }
    pub(in super::super) fn block_send_close(&mut self, cx: &App) -> bool {
        if self
            .job
            .as_ref()
            .is_some_and(|job| matches!(job.kind, JobKind::FileSend))
        {
            if let Some(control) = self.job.as_ref().and_then(|job| job.transfer.as_ref()) {
                control.cancel();
            }
            self.error =
                "Wait for the File Send upload and cleanup before closing the window.".into();
            return true;
        }
        if self.send.dirty(cx) {
            self.error = "Save or discard the Send changes before closing the window.".into();
            return true;
        }
        false
    }
    pub(in super::super) fn send_drawer(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(form) = &self.send.form else {
            return div().into_any_element();
        };
        let generation = form.target.generation;
        let busy = self.job.is_some();
        let disabled = busy || !form.editing || self.send.confirming;
        let auth = selected(&form.auth, cx);
        let policy = self.send.policy.as_ref();
        let mut fields = div()
            .id("send-form-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(design::SPACE_6))
            .flex()
            .flex_col()
            .gap(px(design::SPACE_4))
            .when(form.kind != 2, |el| {
                el.child(field("Send name", &form.fields[0], disabled))
            });
        fields = match form.kind {
            0 => fields.child(field("Text", &form.fields[1], disabled)),
            1 => fields.child(
                div()
                    .p(px(design::SPACE_3))
                    .border_1()
                    .border_color(rgb(LINE))
                    .child(
                        form.file
                            .as_ref()
                            .map(|f| format!("{} · {} bytes", f.name, f.size))
                            .unwrap_or_else(|| {
                                if form.id.is_some() {
                                    form.fields[1].read(cx).value().to_string()
                                } else {
                                    "No file chosen".into()
                                }
                            }),
                    )
                    .when(form.editing && form.id.is_none(), |el| {
                        el.child(
                            action("choose-send-file", "Choose file")
                                .disabled(busy || self.send.picker.is_some())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if this.send.generation == generation {
                                        this.choose_send_file(window, cx);
                                    }
                                })),
                        )
                    }),
            ),
            _ => fields.child(
                div()
                    .text_color(rgb(MUTED))
                    .child("Shared item · existing encrypted content is retained."),
            ),
        };
        fields = fields
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_2))
                    .child(field_label("Deletion date"))
                    .child(
                        select_input(&form.date).w_full().disabled(
                            disabled || policy.is_some_and(|p| p.deletion_hours.is_some()),
                        ),
                    ),
            )
            .when(selected(&form.date, cx) == "custom", |el| {
                el.child(field(
                    "Local date and time · YYYY-MM-DD HH:mm",
                    &form.fields[6],
                    disabled || policy.is_some_and(|p| p.deletion_hours.is_some()),
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_2))
                    .child(field_label("Who can access this Send?"))
                    .child(select_input(&form.auth).w_full().disabled(disabled)),
            )
            .when(auth == "email", |el| {
                el.child(field(
                    "Recipient emails (comma separated)",
                    &form.fields[4],
                    disabled,
                ))
            })
            .when(auth == "password", |el| {
                if form.password_present {
                    return el.child(detail("PASSWORD", "Password protection is enabled.".into()));
                }
                el.child(field_with_input(
                    "Password",
                    &form.fields[5],
                    text_input(&form.fields[5])
                        .disabled(disabled || form.password_present)
                        .suffix(
                            visibility_button(
                                "send-password-visibility".into(),
                                form.password_visible,
                                disabled || form.password_present,
                                "Toggle password visibility".into(),
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    if this.send.generation == generation && this.job.is_none() {
                                        if let Some(form) = &mut this.send.form {
                                            form.password_visible = !form.password_visible;
                                            form.fields[5].update(cx, |state, cx| {
                                                state.set_masked(!form.password_visible, window, cx)
                                            });
                                        }
                                        cx.notify();
                                    }
                                },
                            )),
                        ),
                ))
                .child(
                    action("generate-send-password", "Generate password")
                        .disabled(disabled || form.password_present)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if this.send.generation != generation {
                                return;
                            }
                            match generator::password(&this.generator.password) {
                                Ok(value) => {
                                    if let Some(form) = &this.send.form {
                                        form.fields[5].update(cx, |state, cx| {
                                            state.set_value(value.to_string(), window, cx)
                                        });
                                    }
                                }
                                Err(error) => this.error = format!("{error:#}"),
                            };
                            cx.notify();
                        })),
                )
            })
            .child(field(
                "Maximum access count (optional)",
                &form.fields[3],
                disabled,
            ))
            .child(
                div()
                    .text_size(px(design::FONT_BODY))
                    .text_color(rgb(MUTED))
                    .child(format!("Current access count: {}", form.accesses)),
            )
            .child(field("Private notes", &form.fields[2], disabled));
        for (index, label) in [
            (0, "Hide text by default"),
            (1, "Deactivate this Send"),
            (2, "Hide my email address from recipients"),
        ] {
            if index == 0 && form.kind != 0 {
                continue;
            }
            fields = fields.child(
                Checkbox::new(("send-flag", index))
                    .label(label)
                    .checked(form.flags[index])
                    .disabled(
                        disabled || index == 2 && policy.is_some_and(|p| !p.hide_email_allowed),
                    )
                    .on_click(cx.listener(move |this, checked, _, cx| {
                        if this.send.generation == generation && this.job.is_none() {
                            if let Some(form) = &mut this.send.form {
                                form.flags[index] = *checked;
                            }
                            cx.notify();
                        }
                    })),
            );
        }
        if let Some(progress) = self
            .job
            .as_ref()
            .and_then(|job| job.transfer.as_ref())
            .and_then(|control| control.upload_progress())
        {
            fields = fields.child(div().child(format!("Uploading encrypted file… {progress}%")));
        }
        let target = form.target.clone();
        let owner = cx.entity().downgrade();
        div()
            .id("send-drawer")
            .key_context("HarborSend")
            .track_focus(&form.focus)
            .absolute()
            .right_0()
            .top_0()
            .bottom_0()
            .w(px(520.))
            .flex()
            .flex_col()
            .occlude()
            .shadow_lg()
            .border_l_1()
            .border_color(rgb(LINE))
            .bg(rgb(design::BACKGROUND))
            .on_action(cx.listener(|this, _: &SubmitSend, _, cx| this.submit_send_form(cx)))
            .on_action(
                cx.listener(|this, _: &CancelSend, window, cx| this.cancel_send_form(window, cx)),
            )
            .child(
                div()
                    .p(px(design::SPACE_4))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(if form.id.is_none() {
                        "New Send"
                    } else if form.editing {
                        "Edit Send"
                    } else {
                        "Send details"
                    })
                    .child(action("close-send", "Close").on_click(cx.listener(
                        move |this, _, window, cx| {
                            if this.send.generation == generation {
                                this.cancel_send_form(window, cx);
                            }
                        },
                    ))),
            )
            .when(!self.error.is_empty(), |el| {
                el.child(
                    div()
                        .px(px(design::SPACE_6))
                        .py(px(design::SPACE_2))
                        .text_color(rgb(0xb91c1c))
                        .child(self.error.clone()),
                )
            })
            .when(!self.status.is_empty(), |el| {
                el.child(
                    div()
                        .px(px(design::SPACE_6))
                        .py(px(design::SPACE_2))
                        .text_color(rgb(MUTED))
                        .child(self.status.clone()),
                )
            })
            .child(fields)
            .child(
                div()
                    .p(px(design::SPACE_4))
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .flex_wrap()
                    .gap(px(design::SPACE_2))
                    .when(form.editing, |el| {
                        el.child(
                            primary_action(
                                "save-send",
                                if busy {
                                    "Saving…"
                                } else if form.id.is_none() {
                                    "Create Send"
                                } else {
                                    "Save changes"
                                },
                            )
                            .disabled(busy || self.send.picker.is_some())
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if this.send.generation == generation {
                                        this.submit_send_form(cx);
                                    }
                                },
                            )),
                        )
                    })
                    .when(!form.editing, |el| {
                        el.child(
                            primary_action("edit-send", "Edit")
                                .disabled(busy || policy.is_none_or(|p| p.disabled))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if this.send.generation == generation && this.job.is_none() {
                                        if let Some(form) = &mut this.send.form {
                                            form.editing = true;
                                            form.fields[0]
                                                .update(cx, |state, cx| state.focus(window, cx));
                                        }
                                        cx.notify();
                                    }
                                })),
                        )
                    })
                    .when_some(form.id.as_ref(), |el, id| {
                        let copy_id = id.clone();
                        let copy_target = target.clone();
                        let menu_id = id.clone();
                        let menu_target = target.clone();
                        let menu_owner = owner.clone();
                        let remove = form.initial_auth.as_ref() != "none"
                            && !form.dirty(cx)
                            && !form.initial_flags[1]
                            && policy.is_some_and(|p| {
                                !p.disabled
                                    && p.authentication
                                        == harbor_vault::send_policy::Authentication::Any
                            });
                        el.child(
                            action("copy-send-link", "Copy link")
                                .disabled(busy)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.copy_send_link(&copy_target, &copy_id, window, cx)
                                })),
                        )
                        .child(
                            Button::new("send-detail-actions")
                                .ghost()
                                .label("⋮")
                                .w(px(design::CONTROL_HEIGHT))
                                .h(px(design::CONTROL_HEIGHT))
                                .tooltip("Send actions")
                                .disabled(busy)
                                .dropdown_menu(move |mut menu, _, _| {
                                    if remove {
                                        let weak = menu_owner.clone();
                                        let id = menu_id.clone();
                                        let target = menu_target.clone();
                                        menu = menu.item(
                                            PopupMenuItem::new("Remove authentication").on_click(
                                                move |_, window, cx| {
                                                    let _ = weak.update(cx, |this, cx| {
                                                        this.confirm_send_change(
                                                            &target, &id, false, window, cx,
                                                        )
                                                    });
                                                },
                                            ),
                                        );
                                    }
                                    let weak = menu_owner.clone();
                                    let id = menu_id.clone();
                                    let target = menu_target.clone();
                                    menu.item(PopupMenuItem::new("Delete Send").on_click(
                                        move |_, window, cx| {
                                            let _ = weak.update(cx, |this, cx| {
                                                this.confirm_send_change(
                                                    &target, &id, true, window, cx,
                                                )
                                            });
                                        },
                                    ))
                                }),
                        )
                    })
                    .when(form.editing || busy, |el| {
                        el.child(
                            action(
                                "cancel-send",
                                if busy { "Cancel operation" } else { "Cancel" },
                            )
                            .on_click(move |_, window, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    if this.send.generation == generation {
                                        this.cancel_send_form(window, cx);
                                    }
                                });
                            }),
                        )
                    }),
            )
            .into_any_element()
    }
}
