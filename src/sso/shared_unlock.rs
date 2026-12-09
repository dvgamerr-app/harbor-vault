use super::*;
use std::path::Path;

impl Pending {
    pub(super) fn remember_shared_identity(&self, base: &Path, grant: &Grant) -> Result<()> {
        crate::shared_unlock_account::save(
            base,
            &self.account()?,
            &grant.subject,
            &self.device,
            &crate::shared_unlock_account::Draft::authenticated(
                &grant.token.0,
                &self.feature_flags,
            )?,
        )
    }

    pub(crate) fn shared_subject(&self) -> Option<&str> {
        let Phase::Grant(grant) = &self.phase else {
            return None;
        };
        (self.can_continue()
            && matches!(
                grant.step,
                Step::MasterPassword | Step::DeviceApproval | Step::KeyConnector
            )
            && self.migration.is_none()
            && self.initial_password.is_none()
            && self.tde_registration.is_none())
        .then_some(grant.subject.as_str())
    }

    pub(crate) fn shared_session(
        &mut self,
        base: &Path,
        subject: &str,
        key: Zeroizing<Vec<u8>>,
    ) -> Result<Box<Session>> {
        ensure!(
            self.shared_subject() == Some(subject),
            "Shared unlock needs the matching authenticated SSO account"
        );
        if let Phase::Grant(grant) = &mut self.phase {
            grant.needs_profile_check = true;
        }
        self.refresh_for_unlock(base)?;
        ensure!(
            self.shared_subject() == Some(subject),
            "Authenticated shared-unlock route changed"
        );
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        let login = LoginToken {
            method: LoginMethod::Sso,
            reply: grant.reply_for_unlock()?,
            required_policy: None,
            feature_flags: self.feature_flags.clone(),
        };
        let settings = device::unlock_settings(&grant.token.0)?;
        let result = if crate::key_connector::eligible(&grant.token.0) {
            Session::from_connector_key(
                self.client.clone(),
                self.endpoints.clone(),
                &grant.email,
                settings,
                login,
                key,
                subject,
            )?
        } else {
            Session::from_approved_key(
                self.client.clone(),
                self.endpoints.clone(),
                &grant.email,
                settings,
                login,
                key,
                Some(subject),
            )?
        };
        self.control.check()?;
        match result {
            LoginGrant::Vault(session) => Ok(session),
            LoginGrant::PasswordChange(_) => {
                crate::server_cache::require_password_change(base, &self.endpoints, &grant.email)?;
                anyhow::bail!(
                    "A master-password update is required before shared unlock; continue signing in"
                )
            }
        }
    }
}
