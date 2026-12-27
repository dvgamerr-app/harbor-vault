//! Source new-account TDE registration; existing account keys never enter generation.
use super::*;
use crate::vault_transfer::TransferControl;
use std::path::Path;

/// Non-secret source new-account setup state.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TdeRegistrationStep {
    Loading,
    Ready,
    SignInAgain,
}
pub(super) struct Registration {
    organization: Option<String>,
    written: bool,
}
impl Registration {
    pub(super) fn step(&self) -> TdeRegistrationStep {
        if self.written {
            TdeRegistrationStep::SignInAgain
        } else if self.organization.is_some() {
            TdeRegistrationStep::Ready
        } else {
            TdeRegistrationStep::Loading
        }
    }
}
fn empty_crypto(token: &Value) -> bool {
    ["Key", "PrivateKey", "AccountKeys"].iter().all(|field| {
        let value = property(token, field);
        value.is_null() || (*field != "AccountKeys" && value.as_str() == Some(""))
    })
}
fn new_tde(token: &Value) -> bool {
    let options = property(token, "UserDecryptionOptions");
    property(options, "TrustedDeviceOption").is_object()
        && property(options, "HasMasterPassword").as_bool() == Some(false)
        && trusted_option(token, "HasAdminApproval").as_bool() != Some(true)
        && trusted_option(token, "HasManageResetPasswordPermission").as_bool() != Some(true)
        && trusted_option(token, "IsTdeOffboarding").as_bool() != Some(true)
        && property(token, "ForcePasswordReset").as_bool() != Some(true)
        && property(options, "KeyConnectorOption").is_null()
        && property(token, "ApiUseKeyConnector").as_bool() != Some(true)
}
impl Pending {
    pub(crate) fn retains_online_unlock(&self) -> bool {
        self.is_connector()
            || matches!(&self.phase, Phase::Grant(g) if !g.has_master_password
                && property(property(&g.token.0,"UserDecryptionOptions"),"TrustedDeviceOption").is_object()
                && !empty_crypto(&g.token.0))
    }
    pub(crate) fn prepare_tde_registration(&mut self, base: &Path) -> Result<bool> {
        let Phase::Grant(grant) = &mut self.phase else {
            return Ok(false);
        };
        if self.tde_registration.is_none() {
            if grant.step != Step::DeviceApproval || !new_tde(&grant.token.0) {
                return Ok(false);
            }
            ensure!(
                empty_crypto(&grant.token.0),
                "Account keys already exist. Sign in again to obtain approval"
            );
            grant.step = Step::TdeRegistration;
            self.tde_registration = Some(Registration {
                organization: None,
                written: false,
            });
        }
        let state = self
            .tde_registration
            .as_ref()
            .expect("Registration was prepared");
        if state.written || state.organization.is_some() {
            return Ok(true);
        }
        self.recheck_tde_registration(base)?;
        let id = self.tde_organization()?;
        self.prepare_trust(base)?;
        self.tde_registration.as_mut().unwrap().organization = Some(id);
        Ok(true)
    }
    fn tde_organization(&self) -> Result<String> {
        ensure!(
            !self.organization.is_empty(),
            "Missing SSO organization identifier"
        );
        let response = Json(server::response(self.setup_request(
            reqwest::Method::GET,
            &["organizations", &self.organization, "auto-enroll-status"],
            None,
        )?)?);
        let id = property(&response.0, "Id")
            .as_str()
            .context("Missing TDE organization ID")?;
        server::validate_identifier(id)?;
        Ok(id.into())
    }
    fn recheck_tde_registration(&mut self, base: &Path) -> Result<()> {
        self.alive()?;
        let Phase::Grant(grant) = &mut self.phase else {
            anyhow::bail!("Authenticate with SSO first")
        };
        ensure!(
            grant.step == Step::TdeRegistration
                && new_tde(&grant.token.0)
                && empty_crypto(&grant.token.0),
            "This account cannot create replacement keys. Sign in again"
        );
        grant.needs_profile_check = true;
        self.refresh_for_unlock(base)?;
        let profile = Json(server::response(self.setup_request(
            reqwest::Method::GET,
            &["accounts", "profile"],
            None,
        )?)?);
        self.setup_profile(&profile.0)?;
        ensure!(
            empty_crypto(&profile.0)
                && property(&profile.0, "HasMasterPassword").as_bool() != Some(true)
                && property(&profile.0, "ForcePasswordReset").as_bool() != Some(true),
            "Account encryption changed. Sign in again"
        );
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        ensure!(
            new_tde(&grant.token.0) && empty_crypto(&grant.token.0),
            "Account encryption changed. Sign in again"
        );
        self.control.check()
    }
    pub(crate) fn register_tde(
        &mut self,
        base: &Path,
        commit: &TransferControl,
    ) -> Result<LoginGrant> {
        self.prepare_tde_registration(base)?;
        let state = self
            .tde_registration
            .as_ref()
            .context("TDE setup is unavailable")?;
        ensure!(
            !state.written,
            "Account keys were accepted. Sign in again to finish setup"
        );
        let organization = state
            .organization
            .clone()
            .context("Load the TDE organization first")?;
        self.recheck_tde_registration(base)?;
        ensure!(
            self.tde_organization()? == organization,
            "TDE organization changed. Sign in again"
        );
        self.persist_unlock_sharing_choice(base)?;
        let response = Json(server::response(self.setup_request(
            reqwest::Method::GET,
            &["organizations", &organization, "keys"],
            None,
        )?)?);
        let public = bitwarden_encoding::B64::try_from(
            property(&response.0, "PublicKey")
                .as_str()
                .context("Missing organization public key")?
                .to_owned(),
        )?;
        let generated = bitwarden_core::Client::new(None)
            .crypto()
            .make_user_tde_registration(public)
            .context("Cannot create TDE account keys")?;
        let account = Json(serde_json::to_value(&generated.account_keys_request)?);
        let keys = Json(
            json!({"publicKey":account.0["accountPublicKey"],"encryptedPrivateKey":account.0["userKeyEncryptedAccountPrivateKey"],"accountKeys":account.0,"userKeyId":generated.user_key.key_id().context("Missing generated user key ID")?.to_string()}),
        );
        let device = &generated.trusted_device_keys;
        let device_body = Json(
            json!({"encryptedUserKey":device.protected_user_key.to_string(),"encryptedPublicKey":device.protected_device_public_key.to_string(),"encryptedPrivateKey":device.protected_device_private_key.to_string()}),
        );
        self.recheck_tde_registration(base)?;
        commit.check()?;
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        let subject = grant.subject.clone();
        let remember = grant.trust_choice.unwrap_or_default();
        let combined =
            self.feature_flags["pm-34429-invite-link-auto-confirm"].as_bool() == Some(true);
        commit.begin_commit()?;
        if combined {
            let mut body = Json(
                json!({"keys":keys.0,"organizationId":organization,"accountRecoveryKey":generated.reset_password_key.to_string(),"acceptOrganizationInvite":true}),
            );
            if remember == DeviceTrustChoice::ThisDevice {
                body.0["deviceKeys"] = device_body.0.clone();
            }
            let response = self.setup_request(
                reqwest::Method::POST,
                &["sso-jit-provision-finish", "trusted-device"],
                Some(&body.0),
            )?;
            ensure!(
                response.status().is_success(),
                "TDE setup failed ({}). Check the error before retrying",
                response.status()
            );
            self.tde_registration.as_mut().unwrap().written = true;
        } else {
            let response =
                self.setup_request(reqwest::Method::POST, &["accounts", "keys"], Some(&keys.0))?;
            ensure!(
                response.status().is_success(),
                "Account-key setup failed ({}). Check the error before retrying",
                response.status()
            );
            self.tde_registration.as_mut().unwrap().written = true;
            let reply = Json(server::response(response)?);
            ensure!(
                reply.0.is_object(),
                "Account keys were accepted, but their response was invalid. Sign in again"
            );
            let recovery =
                Json(json!({"resetPasswordKey":generated.reset_password_key.to_string()}));
            let response = self.setup_request(
                reqwest::Method::PUT,
                &[
                    "organizations",
                    &organization,
                    "users",
                    &subject,
                    "reset-password-enrollment",
                ],
                Some(&recovery.0),
            )?;
            ensure!(
                response.status().is_success(),
                "Account keys were accepted, but recovery enrollment failed ({}). Sign in again",
                response.status()
            );
            if remember == DeviceTrustChoice::ThisDevice {
                let response = self.setup_request(
                    reqwest::Method::PUT,
                    &["devices", &self.device, "keys"],
                    Some(&device_body.0),
                )?;
                ensure!(
                    response.status().is_success(),
                    "Account keys were accepted, but device enrollment failed ({}). Sign in again",
                    response.status()
                );
            }
        }
        // The server accepted these keys, so the device key is saved before anything else can fail.
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        let store = &mut grant
            .trust
            .as_mut()
            .context("Missing protected device store")?
            .store;
        store.accept(&Zeroizing::new(device.device_key.to_string()))?;
        store.set_choice(remember)?;
        self.control.check()?;
        let profile = Json(server::response(self.setup_request(
            reqwest::Method::GET,
            &["accounts", "profile"],
            None,
        )?)?);
        self.setup_profile(&profile.0)?;
        ensure!(
            // The reply has another shape than the request; the wrapped key identifies the account.
            property(
                property(
                    property(&profile.0, "AccountKeys"),
                    "PublicKeyEncryptionKeyPair"
                ),
                "WrappedPrivateKey"
            )
            .as_str()
            .is_some_and(|wrapped| {
                account.0["publicKeyEncryptionKeyPair"]["wrappedPrivateKey"].as_str()
                    == Some(wrapped)
            }) && property(&profile.0, "PrivateKey") == &keys.0["encryptedPrivateKey"]
                && property(&profile.0, "HasMasterPassword").as_bool() != Some(true)
                && property(&profile.0, "Key").is_null(),
            "Registered account crypto changed. Sign in again"
        );
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        for name in ["PrivateKey", "AccountKeys"] {
            grant.token.0[name] = property(&profile.0, name).clone();
        }
        let mut options = property(&grant.token.0, "UserDecryptionOptions").clone();
        let mut trusted = property(&options, "TrustedDeviceOption").clone();
        trusted["HasAdminApproval"] = true.into();
        if remember == DeviceTrustChoice::ThisDevice {
            trusted["EncryptedPrivateKey"] = device_body.0["encryptedPrivateKey"].clone();
            trusted["EncryptedUserKey"] = device_body.0["encryptedUserKey"].clone();
        }
        options["TrustedDeviceOption"] = trusted;
        grant.token.0["UserDecryptionOptions"] = options;
        grant.device_attempted = true;
        grant.needs_profile_check = true;
        self.refresh_for_unlock(base)?;
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        let result = Session::from_approved_key(
            self.client.clone(),
            self.endpoints.clone(),
            &grant.email,
            device::unlock_settings(&grant.token.0)?,
            LoginToken {
                method: LoginMethod::Sso,
                reply: grant.reply_for_unlock()?,
                required_policy: None,
                feature_flags: self.feature_flags.clone(),
            },
            Zeroizing::new(generated.user_key.to_encoded().as_ref().to_vec()),
            Some(&grant.subject),
        )?;
        self.finish_unlocked(result, base, commit)
    }
}
