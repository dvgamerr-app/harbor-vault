//! Source initial-password routes; only empty JIT accounts may create account keys.
mod crypto;
use super::*;
use crate::{
    password_policy::Policy,
    signup::{PasswordForm, Risk},
    vault_transfer::TransferControl,
};
use std::path::Path;

fn absent_key(value: &Value, name: &str) -> bool {
    value.is_null() || (name != "AccountKeys" && value.as_str() == Some(""))
}

/// Source setup reasons, separated from changing an existing master password.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitialPasswordKind {
    Jit,
    RecoveryPermission,
    Offboarding,
    Untrusted,
}
/// A submitted offboarding update can only finish signing out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitialPasswordStep {
    Loading,
    Form,
    Confirm(Risk),
    SignInAgain,
    FinishLogout,
}
/// Public setup metadata contains no key, password or bearer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InitialPasswordView {
    pub kind: InitialPasswordKind,
    pub step: InitialPasswordStep,
    pub policy: Policy,
    pub recovery: bool,
}
#[derive(Clone)]
struct Requirements {
    organization: Option<String>,
    recovery: bool,
    policy: Policy,
}
enum FormState {
    Form,
    Ready(PasswordForm, Risk),
    Written,
}
pub(super) struct Setup {
    kind: InitialPasswordKind,
    requirements: Option<Requirements>,
    original_key: Option<Zeroizing<Vec<u8>>>,
    phase: FormState,
}
impl Setup {
    fn view(&self) -> InitialPasswordView {
        InitialPasswordView {
            kind: self.kind,
            step: match self.phase {
                FormState::Written if self.kind == InitialPasswordKind::Offboarding => {
                    InitialPasswordStep::FinishLogout
                }
                FormState::Written => InitialPasswordStep::SignInAgain,
                FormState::Ready(_, risk) => InitialPasswordStep::Confirm(risk),
                FormState::Form
                    if self.requirements.is_none()
                        && self.kind != InitialPasswordKind::Untrusted =>
                {
                    InitialPasswordStep::Loading
                }
                FormState::Form => InitialPasswordStep::Form,
            },
            policy: self
                .requirements
                .as_ref()
                .map(|r| r.policy)
                .unwrap_or_default(),
            recovery: self.requirements.as_ref().is_some_and(|r| r.recovery),
        }
    }
}
impl Pending {
    pub(crate) fn initial_password_view(&self) -> Option<InitialPasswordView> {
        if let Some(setup) = &self.initial_password {
            return Some(setup.view());
        }
        if matches!(&self.phase,Phase::Grant(g) if g.step==Step::SetMasterPassword) {
            return Some(InitialPasswordView {
                kind: InitialPasswordKind::Jit,
                step: InitialPasswordStep::Loading,
                policy: Policy::default(),
                recovery: false,
            });
        }
        None
    }
    pub(crate) fn prepare_initial_password(&mut self, base: &Path) -> Result<()> {
        if self.initial_password.is_none() {
            let Phase::Grant(grant) = &mut self.phase else {
                return Ok(());
            };
            if grant.step != Step::SetMasterPassword {
                return Ok(());
            }
            grant.needs_profile_check = true;
            self.refresh_for_unlock(base)?;
            let Phase::Grant(grant) = &self.phase else {
                unreachable!()
            };
            ensure!(
                property(&grant.token.0, "ForcePasswordReset").as_bool() != Some(true),
                "Complete the administrator password reset first"
            );
            let existing = ["PrivateKey", "AccountKeys"]
                .iter()
                .any(|name| !absent_key(property(&grant.token.0, name), name));
            self.initial_password = Some(Setup {
                kind: if existing {
                    InitialPasswordKind::Untrusted
                } else {
                    InitialPasswordKind::Jit
                },
                requirements: None,
                original_key: None,
                phase: FormState::Form,
            });
        }
        if self
            .initial_password
            .as_ref()
            .is_some_and(|s| s.kind != InitialPasswordKind::Untrusted && s.requirements.is_none())
        {
            let kind = self.initial_password.as_ref().unwrap().kind;
            let requirements = self.initial_requirements(base, kind)?;
            self.initial_password.as_mut().unwrap().requirements = Some(requirements);
        }
        Ok(())
    }
    pub(crate) fn stage_initial_password(
        &mut self,
        mut session: Box<Session>,
        base: &Path,
    ) -> Result<Option<Box<Session>>> {
        let Phase::Grant(grant) = &mut self.phase else {
            return Ok(Some(session));
        };
        let offboarding =
            trusted_option(&grant.token.0, "IsTdeOffboarding").as_bool() == Some(true);
        let permission = !grant.has_master_password
            && trusted_option(&grant.token.0, "HasManageResetPasswordPermission").as_bool()
                == Some(true);
        if !offboarding && !permission {
            return Ok(Some(session));
        }
        let key = session.copy_account_key();
        self.store = session.take_remembered_device();
        grant.step = Step::SetMasterPassword;
        grant.approval = None;
        grant.approved_key = None;
        grant.trust = None;
        grant.trust_choice = Some(DeviceTrustChoice::NotThisDevice);
        self.initial_password = Some(Setup {
            kind: if offboarding {
                InitialPasswordKind::Offboarding
            } else {
                InitialPasswordKind::RecoveryPermission
            },
            requirements: None,
            original_key: Some(key),
            phase: FormState::Form,
        });
        self.prepare_initial_password(base)?;
        Ok(None)
    }
    pub(super) fn setup_request(
        &self,
        method: reqwest::Method,
        segments: &[&str],
        body: Option<&Value>,
    ) -> Result<reqwest::blocking::Response> {
        let Phase::Grant(grant) = &self.phase else {
            anyhow::bail!("Authenticate with SSO first")
        };
        let mut request = self
            .client
            .request(
                method,
                super::connector::api_url(&self.endpoints, segments)?,
            )
            .bearer_auth(
                grant.token.0["access_token"]
                    .as_str()
                    .context("Missing authenticated setup bearer")?,
            );
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request
            .send()
            .map_err(reqwest::Error::without_url)
            .context("Cannot complete authenticated setup request")?;
        if segments == ["accounts", "profile"]
            && matches!(
                response.status(),
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            )
        {
            return Err(SessionExpired.into());
        }
        Ok(response)
    }
    pub(super) fn setup_profile(&self, profile: &Value) -> Result<()> {
        let Phase::Grant(grant) = &self.phase else {
            anyhow::bail!("Authenticate with SSO first")
        };
        ensure!(
            property(profile, "Id").as_str() == Some(grant.subject.as_str()),
            "Initial-password account changed. Sign in again"
        );
        let email = property(profile, "Email")
            .as_str()
            .context("Missing authenticated setup email")?;
        ensure!(
            !email.chars().any(char::is_control) && email.trim().to_lowercase() == grant.email,
            "Initial-password email changed. Sign in again"
        );
        let connector = property(profile, "UsesKeyConnector");
        ensure!(
            connector.is_null() || connector.is_boolean(),
            "Invalid setup account unlock status"
        );
        ensure!(
            connector.as_bool() != Some(true),
            "Account now uses Key Connector. Sign in again"
        );
        let master = property(profile, "HasMasterPassword");
        ensure!(
            master.is_null() || master.is_boolean(),
            "Invalid current master-password status"
        );
        Ok(())
    }
    fn recheck_initial_write(&mut self, base: &Path) -> Result<()> {
        self.refresh_for_unlock(base)?;
        let profile = Json(server::response(self.setup_request(
            reqwest::Method::GET,
            &["accounts", "profile"],
            None,
        )?)?);
        self.setup_profile(&profile.0)?;
        ensure!(
            property(&profile.0, "HasMasterPassword").as_bool() != Some(true),
            "This account already has a master password. Sign in again"
        );
        ensure!(
            property(&profile.0, "ForcePasswordReset").as_bool() != Some(true),
            "Administrator password reset is required. Sign in again"
        );
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        for field in ["Key", "PrivateKey", "AccountKeys"] {
            ensure!(
                property(&profile.0, field) == property(&grant.token.0, field),
                "Account encryption changed while preparing the password. Sign in again"
            );
        }
        self.control.check()
    }
    fn initial_requirements(
        &mut self,
        base: &Path,
        kind: InitialPasswordKind,
    ) -> Result<Requirements> {
        self.alive()?;
        let Phase::Grant(grant) = &mut self.phase else {
            anyhow::bail!("Authenticate with SSO first")
        };
        grant.needs_profile_check = true;
        self.refresh_for_unlock(base)?;
        ensure!(
            !matches!(&self.phase,Phase::Grant(grant) if property(&grant.token.0,"ForcePasswordReset").as_bool()==Some(true)),
            "Administrator password reset is required. Sign in again"
        );
        let sync = Json(server::response(self.setup_request(
            reqwest::Method::GET,
            &["sync"],
            None,
        )?)?);
        self.setup_profile(property(&sync.0, "Profile"))?;
        ensure!(
            property(property(&sync.0, "Profile"), "HasMasterPassword").as_bool() != Some(true),
            "This account already has a master password. Sign in again"
        );
        if kind == InitialPasswordKind::Jit {
            let Phase::Grant(grant) = &self.phase else {
                unreachable!()
            };
            for name in ["Key", "PrivateKey", "AccountKeys"] {
                ensure!(
                    absent_key(property(&grant.token.0, name), name)
                        && absent_key(property(property(&sync.0, "Profile"), name), name),
                    "This account already has encryption keys. Sign in again"
                );
            }
        }
        if kind == InitialPasswordKind::Offboarding {
            return Ok(Requirements {
                organization: None,
                recovery: false,
                policy: Policy::from_sync(&sync.0)?,
            });
        }
        ensure!(
            !self.organization.is_empty(),
            "Missing SSO organization identifier"
        );
        let organization = Json(server::response(self.setup_request(
            reqwest::Method::GET,
            &["organizations", &self.organization, "auto-enroll-status"],
            None,
        )?)?);
        let id = property(&organization.0, "Id")
            .as_str()
            .context("Missing authenticated setup organization ID")?;
        server::validate_identifier(id)?;
        let recovery = property(&organization.0, "ResetPasswordEnabled")
            .as_bool()
            .context("Missing organization recovery policy")?;
        let response = self.setup_request(
            reqwest::Method::GET,
            &["organizations", id, "policies", "master-password"],
            None,
        )?;
        let policy = if response.status() == StatusCode::NOT_FOUND {
            Policy::default()
        } else {
            let response = Json(server::response(response)?);
            let enabled = property(&response.0, "Enabled")
                .as_bool()
                .context("Missing master-password policy status")?;
            if enabled {
                Policy::from_identity(
                    &json!({"MasterPasswordPolicy":property(&response.0,"Data")}),
                )?
            } else {
                Policy::default()
            }
        };
        self.control.check()?;
        Ok(Requirements {
            organization: Some(id.into()),
            recovery,
            policy,
        })
    }
    pub(crate) fn prepare_initial_form(
        &mut self,
        base: &Path,
        form: PasswordForm,
        commit: &TransferControl,
    ) -> Result<bool> {
        self.prepare_initial_password(base)?;
        let setup = self
            .initial_password
            .as_mut()
            .context("No initial-password form is active")?;
        ensure!(
            setup.kind != InitialPasswordKind::Untrusted && matches!(setup.phase, FormState::Form),
            "Return to a usable password form first"
        );
        crate::registration::validate_password_form(
            &form.password,
            &form.confirmation,
            Some(&form.hint),
        )?;
        commit.check()?;
        let email = match &self.phase {
            Phase::Grant(g) => g.email.as_str(),
            _ => anyhow::bail!("Authenticate with SSO first"),
        };
        let score = crate::registration::password_strength(&form.password, email)?
            .context("Password strength is unavailable")?;
        let exposed =
            form.check_breaches && crate::registration::password_breaches(&form.password)? > 0;
        let risk = match (score < 3, exposed) {
            (false, false) => Risk::None,
            (true, false) => Risk::Weak,
            (false, true) => Risk::Exposed,
            (true, true) => Risk::WeakAndExposed,
        };
        commit.check()?;
        setup.phase = FormState::Ready(form, risk);
        Ok(risk != Risk::None)
    }
    pub(crate) fn edit_initial_password(&mut self) -> Result<()> {
        let setup = self
            .initial_password
            .as_mut()
            .context("No initial-password form is active")?;
        ensure!(
            !matches!(setup.phase, FormState::Written),
            "Password was accepted. Sign in again"
        );
        setup.phase = FormState::Form;
        Ok(())
    }
    pub(crate) fn initial_logout_required(&self) -> bool {
        self.initial_password.as_ref().is_some_and(|setup| {
            setup.kind == InitialPasswordKind::Offboarding
                && matches!(setup.phase, FormState::Written)
        })
    }
    fn accept_initial_unlock(&mut self, unlock: &Value, salt: &str) -> Result<Value> {
        let Phase::Grant(grant) = &mut self.phase else {
            anyhow::bail!("Authenticate with SSO first")
        };
        let mut options = property(&grant.token.0, "UserDecryptionOptions").clone();
        ensure!(options.is_object(), "Invalid account decryption options");
        options["HasMasterPassword"] = true.into();
        options["MasterPasswordUnlock"] = json!({"Kdf":unlock["kdf"],"Salt":salt,"MasterKeyEncryptedUserKey":unlock["masterKeyWrappedUserKey"]});
        grant.token.0["UserDecryptionOptions"] = options;
        let kdf = password_prelogin::settings(&unlock["kdf"])?;
        for (token, name) in [
            ("Kdf", "kdf"),
            ("KdfIterations", "kdfIterations"),
            ("KdfMemory", "kdfMemory"),
            ("KdfParallelism", "kdfParallelism"),
        ] {
            grant.token.0[token] = kdf[name].clone();
        }
        grant.has_master_password = true;
        Ok(kdf)
    }
    pub(crate) fn finish_initial_password(
        &mut self,
        base: &Path,
        commit: &TransferControl,
    ) -> Result<Option<LoginGrant>> {
        let mut setup = self
            .initial_password
            .take()
            .context("No initial-password form is active")?;
        let result = (|| {
            let FormState::Ready(form, _) = &setup.phase else {
                anyhow::bail!("Review the password form first")
            };
            ensure!(
                setup.kind != InitialPasswordKind::Untrusted,
                "Use a trusted device or ask your admin to assign a password"
            );
            commit.check()?;
            let requirements = self.initial_requirements(base, setup.kind)?;
            let previous = setup
                .requirements
                .as_ref()
                .context("Load organization requirements first")?;
            if requirements.organization != previous.organization
                || requirements.recovery != previous.recovery
            {
                setup.requirements = None;
                anyhow::bail!("Organization setup requirements changed. Review them again");
            }
            setup.requirements = Some(requirements.clone());
            let Phase::Grant(grant) = &self.phase else {
                unreachable!()
            };
            let score = crate::registration::password_strength(&form.password, &grant.email)?;
            ensure!(
                requirements.policy.accepts(score, &form.password),
                "Master password does not meet your organization's requirements"
            );
            let settings = device::unlock_settings(&grant.token.0)?;
            let salt = password_prelogin::salt(&settings, &grant.email)?.to_owned();
            let public = if setup.kind == InitialPasswordKind::Jit {
                let id = requirements
                    .organization
                    .as_deref()
                    .context("Missing setup organization")?;
                let response = Json(server::response(self.setup_request(
                    reqwest::Method::GET,
                    &["organizations", id, "keys"],
                    None,
                )?)?);
                Some(
                    property(&response.0, "PublicKey")
                        .as_str()
                        .context("Missing organization public key")?
                        .to_owned(),
                )
            } else {
                None
            };
            let keys = crypto::make(crypto::Request {
                api: &self.endpoints.api,
                password: &form.password,
                salt: &salt,
                hint: &form.hint,
                identifier: &self.organization,
                kind: setup.kind,
                existing: setup.original_key.as_deref().map(|key| key.as_slice()),
                settings: &settings,
                org_public: public.as_deref(),
                recovery: requirements.recovery && setup.kind == InitialPasswordKind::Jit,
            })?;
            self.recheck_initial_write(base)?;
            self.control.check()?;
            commit.begin_commit()?;
            let Phase::Grant(grant) = &self.phase else {
                unreachable!()
            };
            crate::server_cache::require_password_change(base, &self.endpoints, &grant.email)?;
            let invite =
                self.feature_flags["pm-34429-invite-link-auto-confirm"].as_bool() == Some(true);
            let mut body = keys.body;
            let route = if setup.kind == InitialPasswordKind::Offboarding {
                "update-tde-offboarding-password"
            } else {
                "set-password"
            };
            let path = if setup.kind == InitialPasswordKind::Jit && invite {
                body.0["acceptOrganizationInvite"] = true.into();
                vec!["sso-jit-provision-finish", "password"]
            } else {
                vec!["accounts", route]
            };
            let method = if setup.kind == InitialPasswordKind::Offboarding {
                reqwest::Method::PUT
            } else {
                reqwest::Method::POST
            };
            let response = self.setup_request(method, &path, Some(&body.0))?;
            ensure!(
                response.status().is_success(),
                "Initial password update failed ({})",
                response.status()
            );
            let password = Zeroizing::new(form.password.to_string());
            setup.phase = FormState::Written;
            setup.original_key = None;
            if setup.kind == InitialPasswordKind::RecoveryPermission {
                self.accept_initial_unlock(&keys.unlock.0, &salt)?;
            }
            let recovery = if requirements.recovery
                && setup.kind == InitialPasswordKind::RecoveryPermission
            {
                let id = requirements
                    .organization
                    .as_deref()
                    .context("Missing recovery organization")?;
                let response = Json(server::response(self.setup_request(
                    reqwest::Method::GET,
                    &["organizations", id, "keys"],
                    None,
                )?)?);
                let public=property(&response.0,"PublicKey").as_str().context("Password was accepted, but organization recovery keys are unavailable. Sign in again")?;
                Some(crypto::recovery_request(
                    &keys.user,
                    public,
                    &body.0["masterPasswordHash"],
                )?)
            } else {
                keys.recovery
            };
            if let Some(recovery) = recovery {
                let Phase::Grant(grant) = &self.phase else {
                    unreachable!()
                };
                let response = self.setup_request(
                    reqwest::Method::PUT,
                    &[
                        "organizations",
                        requirements
                            .organization
                            .as_deref()
                            .context("Missing recovery organization")?,
                        "users",
                        &grant.subject,
                        "reset-password-enrollment",
                    ],
                    Some(&recovery.0),
                )?;
                ensure!(
                    response.status().is_success(),
                    "Password was accepted but recovery enrollment failed ({}). Sign in again",
                    response.status()
                );
            }
            if setup.kind == InitialPasswordKind::Offboarding {
                return Ok(None);
            }
            let profile = Json(server::response(self.setup_request(
                reqwest::Method::GET,
                &["accounts", "profile"],
                None,
            )?)?);
            self.setup_profile(&profile.0)?;
            if let Some(private) = &keys.new_private {
                ensure!(
                    property(
                        property(
                            property(&profile.0, "AccountKeys"),
                            "PublicKeyEncryptionKeyPair"
                        ),
                        "WrappedPrivateKey"
                    )
                    .as_str()
                        == Some(private.as_str()),
                    "Accepted JIT account keys changed. Sign in again"
                );
                ensure!(
                    crate::v2_crypto::approved_account(&keys.user, &profile.0)?.is_some(),
                    "Missing verified V2 JIT state"
                );
            }
            let Phase::Grant(grant) = &mut self.phase else {
                unreachable!()
            };
            for name in ["Key", "PrivateKey", "AccountKeys"] {
                grant.token.0[name] = property(&profile.0, name).clone();
            }
            let kdf = self.accept_initial_unlock(&keys.unlock.0, &salt)?;
            let Phase::Grant(grant) = &mut self.phase else {
                unreachable!()
            };
            grant.step = Step::MasterPassword;
            grant.needs_profile_check = true;
            self.refresh_for_unlock(base)?;
            let Phase::Grant(grant) = &self.phase else {
                unreachable!()
            };
            let master = server::derive(&password, &salt, &kdf)?;
            let result = Session::from_login(
                self.client.clone(),
                self.endpoints.clone(),
                &grant.email,
                &master,
                &password,
                kdf,
                LoginToken {
                    method: LoginMethod::Sso,
                    reply: grant.reply_for_unlock()?,
                    required_policy: None,
                    feature_flags: self.feature_flags.clone(),
                },
            )?;
            self.finish_unlocked(result, base, commit).map(Some)
        })();
        match result {
            Ok(Some(grant)) => Ok(Some(grant)),
            other => {
                if other.is_err() && !matches!(setup.phase, FormState::Written) {
                    setup.phase = FormState::Form;
                }
                self.initial_password = Some(setup);
                other
            }
        }
    }
}
