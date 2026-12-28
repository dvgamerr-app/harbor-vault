//! Source SSO decryption options, authenticated approval and device trust transitions.
use super::*;
use crate::{trusted_device, vault_transfer::TransferControl};
use std::path::Path;

pub(super) fn trusted_option<'a>(token: &'a Value, name: &str) -> &'a Value {
    property(
        property(
            property(token, "UserDecryptionOptions"),
            "TrustedDeviceOption",
        ),
        name,
    )
}
impl Pending {
    pub(super) fn persist_unlock_sharing_choice(&self, base: &Path) -> Result<()> {
        let Phase::Grant(grant) = &self.phase else {
            anyhow::bail!("Authenticate with SSO first");
        };
        ensure!(
            matches!(grant.step, Step::DeviceApproval | Step::TdeRegistration),
            "Device sharing choice is unavailable"
        );
        let account = server::SavedAccount::from_endpoints(&self.endpoints, &grant.email)?;
        crate::shared_unlock_state::Store::new(base, &account, &grant.subject)?
            .persist_trust_choice(grant.trust_choice.unwrap_or_default())
    }
    pub(crate) fn start_admin_approval(
        &mut self,
        base: &Path,
        commit: &TransferControl,
    ) -> Result<Option<LoginGrant>> {
        self.alive()?;
        let Phase::Grant(grant) = &self.phase else {
            anyhow::bail!("Authenticate with SSO first")
        };
        ensure!(
            grant.step == Step::DeviceApproval
                && trusted_option(&grant.token.0, "HasAdminApproval").as_bool() == Some(true),
            "Admin approval is unavailable"
        );
        self.recheck_device_grant(base)?;
        self.prepare_trust(base)?;
        self.persist_unlock_sharing_choice(base)?;
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        grant.approval = None;
        grant.approved_key = None;
        grant.admin_from_login = false;
        if let Some(trust) = &mut grant.trust {
            trust.enrollment = None;
        }
        let store = crate::admin_request::Store::new(
            base,
            &self.endpoints,
            &grant.email,
            &grant.subject,
            &self.device,
        )?;
        if let Some(approval) = crate::device_login::Approval::load_admin(
            self.client.clone(),
            self.endpoints.clone(),
            &grant.email,
            &self.device,
            store,
            self.control.clone(),
        )? {
            grant.approval = Some(approval);
            return self.poll_device_approval(base, commit);
        }
        self.create_admin_approval(base)?;
        Ok(None)
    }
    fn create_admin_approval(&mut self, base: &Path) -> Result<()> {
        let Phase::Grant(grant) = &mut self.phase else {
            anyhow::bail!("Authenticate with SSO first")
        };
        let store = crate::admin_request::Store::new(
            base,
            &self.endpoints,
            &grant.email,
            &grant.subject,
            &self.device,
        )?;
        let bearer = grant.token.0["access_token"]
            .as_str()
            .context("Missing authenticated SSO bearer")?;
        grant.approval = Some(crate::device_login::Approval::start_admin(
            self.client.clone(),
            self.endpoints.clone(),
            &grant.email,
            &self.device,
            store,
            bearer,
            self.control.clone(),
        )?);
        Ok(())
    }
    pub(crate) fn try_admin_approval(
        &mut self,
        base: &Path,
        commit: &TransferControl,
    ) -> Result<Option<LoginGrant>> {
        let Phase::Grant(grant) = &mut self.phase else {
            return Ok(None);
        };
        if grant.step != Step::DeviceApproval || grant.admin_attempted {
            return Ok(None);
        }
        grant.admin_attempted = true;
        let store = crate::admin_request::Store::new(
            base,
            &self.endpoints,
            &grant.email,
            &grant.subject,
            &self.device,
        )?;
        let Some(approval) = crate::device_login::Approval::load_admin(
            self.client.clone(),
            self.endpoints.clone(),
            &grant.email,
            &self.device,
            store,
            self.control.clone(),
        )?
        else {
            return Ok(None);
        };
        grant.approval = Some(approval);
        grant.admin_from_login = true;
        self.recheck_device_grant(base)?;
        self.prepare_trust(base)?;
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        let bearer = grant.token.0["access_token"]
            .as_str()
            .context("Missing authenticated SSO bearer")?;
        let result = grant.approval.as_mut().unwrap().poll(Some(bearer));
        match result {
            Ok(Some(key)) => {
                grant.approved_key = Some(key);
                self.unlock_device_key(base, commit).map(Some)
            }
            Ok(None) => {
                grant.approval = None;
                Ok(None)
            }
            Err(error) if error.is::<crate::device_login::AdminRequestGone>() => {
                if matches!(
                    error.downcast_ref::<crate::device_login::AdminRequestGone>(),
                    Some(crate::device_login::AdminRequestGone::Missing)
                ) {
                    grant.approval.as_ref().unwrap().forget_admin()?;
                }
                grant.approval = None;
                Ok(None)
            }
            Err(error) => {
                grant.approval = None;
                Err(error)
            }
        }
    }
    pub(super) fn prepare_trust(&mut self, base: &Path) -> Result<()> {
        let Phase::Grant(grant) = &mut self.phase else {
            return Ok(());
        };
        if property(
            property(&grant.token.0, "UserDecryptionOptions"),
            "TrustedDeviceOption",
        )
        .is_null()
            || grant.trust.is_some()
        {
            return Ok(());
        }
        let store = trusted_device::Store::load(
            base,
            &self.endpoints,
            &grant.email,
            &grant.subject,
            &self.device,
        )?;
        if grant.trust_choice.is_none() {
            grant.trust_choice = Some(store.choice());
        }
        grant.trust = Some(TrustState {
            store,
            enrollment: None,
        });
        Ok(())
    }
    pub(crate) fn set_device_trust_choice(
        &mut self,
        choice: DeviceTrustChoice,
        base: &Path,
    ) -> Result<()> {
        self.alive()?;
        let Phase::Grant(grant) = &mut self.phase else {
            anyhow::bail!("Authenticate with SSO first");
        };
        ensure!(
            (grant.step == Step::DeviceApproval
                || (grant.step == Step::TdeRegistration
                    && self
                        .tde_registration
                        .as_ref()
                        .is_some_and(|state| state.step() == super::TdeRegistrationStep::Ready)))
                && grant.approval.is_none(),
            "Choose device trust before selecting an approval option"
        );
        grant.trust_choice = Some(choice);
        self.prepare_trust(base)?;
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        grant
            .trust
            .as_mut()
            .context("This account does not support device trust")?
            .store
            .set_choice(choice)
    }
    pub(crate) fn start_device_approval(&mut self, base: &Path) -> Result<()> {
        self.alive()?;
        let Phase::Grant(grant) = &self.phase else {
            anyhow::bail!("Authenticate with SSO first");
        };
        ensure!(
            grant.can_approve_from_device(),
            "Approval from another device is unavailable"
        );
        self.recheck_device_grant(base)?;
        self.persist_unlock_sharing_choice(base)?;
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        grant.approval = None;
        grant.approved_key = None;
        grant.admin_from_login = false;
        if let Some(trust) = &mut grant.trust {
            trust.enrollment = None;
        }
        grant.approval = Some(crate::device_login::Approval::start(
            self.client.clone(),
            self.endpoints.clone(),
            &grant.email,
            &self.device,
            self.control.clone(),
        )?);
        Ok(())
    }
    pub(crate) fn back_from_device_approval(&mut self) -> Result<()> {
        self.alive()?;
        let Phase::Grant(grant) = &mut self.phase else {
            anyhow::bail!("Authenticate with SSO first");
        };
        ensure!(
            grant.step == Step::DeviceApproval,
            "Device approval is unavailable"
        );
        grant.approval = None;
        grant.approved_key = None;
        if let Some(trust) = &mut grant.trust {
            trust.enrollment = None;
        }
        Ok(())
    }
    pub(crate) fn device_approval_ready(&mut self) -> bool {
        match &mut self.phase {
            Phase::Grant(grant) if grant.approved_key.is_none() => grant
                .approval
                .as_mut()
                .is_some_and(|approval| approval.ready()),
            _ => false,
        }
    }
    pub(crate) fn resend_device_approval(&mut self, base: &Path) -> Result<()> {
        self.recheck_device_grant(base)?;
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        ensure!(
            grant.approved_key.is_none(),
            "Approval was already received"
        );
        grant
            .approval
            .as_mut()
            .context("Request approval from another device first")?
            .resend_notification()
    }
    fn recheck_device_grant(&mut self, base: &Path) -> Result<()> {
        self.alive()?;
        let Phase::Grant(grant) = &mut self.phase else {
            anyhow::bail!("Authenticate with SSO first");
        };
        grant.needs_profile_check = true;
        self.refresh_for_unlock(base)
    }
    pub(crate) fn poll_device_approval(
        &mut self,
        base: &Path,
        commit: &TransferControl,
    ) -> Result<Option<LoginGrant>> {
        let Phase::Grant(grant) = &mut self.phase else {
            anyhow::bail!("Authenticate with SSO first");
        };
        if grant
            .approval
            .as_ref()
            .is_some_and(|approval| approval.expired())
            && grant.approved_key.is_none()
        {
            grant.approval = None;
            anyhow::bail!("Approval request expired. Request approval again");
        }
        self.recheck_device_grant(base)?;
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        ensure!(
            grant.step == Step::DeviceApproval,
            "This account needs another unlock method"
        );
        if grant.approved_key.is_none() {
            let bearer = grant.token.0["access_token"]
                .as_str()
                .context("Missing authenticated SSO bearer")?;
            let response = grant
                .approval
                .as_mut()
                .context("Request approval from another device first")?
                .poll(Some(bearer));
            let key = match response {
                Ok(Some(key)) => key,
                Ok(None) => {
                    return Ok(None);
                }
                Err(error) if error.is::<crate::device_login::AdminRequestGone>() => {
                    grant.approval.as_ref().unwrap().forget_admin()?;
                    grant.approval = None;
                    self.create_admin_approval(base)?;
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
            grant.approved_key = Some(key);
        }
        self.unlock_device_key(base, commit).map(Some)
    }
    pub(crate) fn try_trusted_device(
        &mut self,
        base: &Path,
        commit: &TransferControl,
    ) -> Result<Option<LoginGrant>> {
        let Phase::Grant(grant) = &self.phase else {
            return Ok(None);
        };
        if grant.step != Step::DeviceApproval || grant.device_attempted {
            return Ok(None);
        }
        self.prepare_trust(base)?;
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        grant.device_attempted = true;
        let Some(trust) = &mut grant.trust else {
            return Ok(None);
        };
        if !trust.store.has_key() {
            return Ok(None);
        }
        let option = property(
            property(&grant.token.0, "UserDecryptionOptions"),
            "TrustedDeviceOption",
        );
        if ["EncryptedPrivateKey", "EncryptedUserKey"]
            .iter()
            .any(|name| {
                property(option, name).is_null() || property(option, name).as_str() == Some("")
            })
        {
            let response = self
                .client
                .post(format!("{}/devices/lost-trust", self.endpoints.api))
                .header("Device-Identifier", &self.device)
                .bearer_auth(
                    grant.token.0["access_token"]
                        .as_str()
                        .context("Missing SSO bearer")?,
                )
                .send()
                .context("Cannot report missing device-trust wrapping")?;
            if matches!(
                response.status(),
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            ) {
                return Err(SessionExpired.into());
            }
            server::response(response)?;
            grant.device_notice=Some("This device needs approval again; the server did not supply its trusted-device keys.".into());
            return Ok(None);
        }
        match trust.store.decrypt(option) {
            Ok(Some(key)) => grant.approved_key = Some(key),
            Ok(None) => return Ok(None),
            Err(error) => {
                trust
                    .store
                    .forget_key()
                    .context("Cannot remove invalid trusted-device proof")?;
                grant.device_notice = Some(format!(
                    "Device trust no longer unlocks this account. Choose an approval option. {error:#}"
                ));
                return Ok(None);
            }
        }
        self.recheck_device_grant(base)?;
        self.unlock_device_key(base, commit).map(Some)
    }
    pub(super) fn unlock_device_key(
        &mut self,
        base: &Path,
        commit: &TransferControl,
    ) -> Result<LoginGrant> {
        let Phase::Grant(grant) = &self.phase else {
            anyhow::bail!("Authenticate with SSO first");
        };
        let key = grant
            .approved_key
            .as_ref()
            .context("No approved user key is available")?;
        let result = Session::from_approved_key(
            self.client.clone(),
            self.endpoints.clone(),
            &grant.email,
            unlock_settings(&grant.token.0)?,
            LoginToken {
                method: LoginMethod::Sso,
                reply: grant.reply_for_unlock()?,
                required_policy: None,
                feature_flags: self.feature_flags.clone(),
            },
            Zeroizing::new(key.to_vec()),
            Some(&grant.subject),
        )?;
        self.finish_unlocked(result, base, commit)
    }
    pub(super) fn finish_unlocked(
        &mut self,
        mut result: LoginGrant,
        base: &Path,
        commit: &TransferControl,
    ) -> Result<LoginGrant> {
        self.control.check()?;
        if let Phase::Grant(grant) = &self.phase
            && !grant.admin_from_login
            && let Some(approval) = &grant.approval
        {
            if approval.is_admin() {
                approval.forget_admin()?;
            } else {
                crate::admin_request::Store::new(
                    base,
                    &self.endpoints,
                    &grant.email,
                    &grant.subject,
                    &self.device,
                )?
                .clear()?;
            }
        }
        let remember = match &self.phase {
            Phase::Grant(grant) => grant.trust_choice.unwrap_or_default(),
            _ => anyhow::bail!("Authenticate with SSO first"),
        };
        if let LoginGrant::Vault(session) = &result
            && remember == DeviceTrustChoice::ThisDevice
        {
            self.prepare_trust(base)?;
            let Phase::Grant(grant) = &mut self.phase else {
                unreachable!()
            };
            if let Some(trust) = &mut grant.trust {
                // Automatic unlock already has a valid device proof; only a chosen approval enrolls.
                if !grant.device_attempted || grant.approval.is_some() || !trust.store.has_key() {
                    if trust.enrollment.is_none() {
                        trust.enrollment = Some(session.trust_enrollment()?);
                    }
                    trust
                        .enrollment
                        .as_mut()
                        .expect("Enrollment was prepared")
                        .finish(
                            &mut trust.store,
                            &self.client,
                            &self.endpoints,
                            grant.token.0["access_token"]
                                .as_str()
                                .context("Missing SSO bearer")?,
                            &self.control,
                            commit,
                        )?;
                    grant.device_notice=Some("This device is remembered for future SSO logins. Offline master-password unlock still depends on the account's password wrapping.".into());
                }
            }
        }
        self.control.check()?;
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        if grant.admin_from_login
            && let Some(approval) = &grant.approval
        {
            approval.forget_admin()?;
        }
        if let Some(mut store) = self.store.take() {
            if self.email.trim().to_lowercase() != grant.email {
                store = Store::new(base, &self.endpoints, &grant.email, &self.device)?;
            }
            store.accept_reply(&grant.token.0)?;
            if let LoginGrant::Vault(session) = &mut result {
                session.set_remembered_device(Some(store));
            }
        }
        Ok(result)
    }
}
pub(super) fn unlock_settings(token: &Value) -> Result<Value> {
    let nested = property(
        property(token, "UserDecryptionOptions"),
        "MasterPasswordUnlock",
    );
    if nested.is_null() {
        return Ok(
            json!({"kdf":property(token,"Kdf"),"kdfIterations":property(token,"KdfIterations"),"kdfMemory":property(token,"KdfMemory"),"kdfParallelism":property(token,"KdfParallelism")}),
        );
    }
    let mut settings = password_prelogin::settings(property(nested, "Kdf"))?;
    settings["kdfSalt"] = property(nested, "Salt").clone();
    Ok(settings)
}
