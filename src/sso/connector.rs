//! Key Connector confirmation, new-account enrollment and enrolled SSO unlock.
use super::*;

/// Non-secret domain confirmation bound to one authenticated new-account grant.
#[derive(Clone, PartialEq, Eq)]
pub struct KeyConnectorConfirmation {
    pub domain: String,
    pub organization_name: Option<String>,
    url: reqwest::Url,
    subject: String,
    organization: String,
}

pub(super) fn api_url(endpoints: &Endpoints, segments: &[&str]) -> Result<reqwest::Url> {
    let mut url = reqwest::Url::parse(&endpoints.api)?;
    url.path_segments_mut()
        .map_err(|()| anyhow::anyhow!("Invalid SSO API URL"))?
        .pop_if_empty()
        .extend(segments.iter().copied());
    Ok(url)
}

impl Pending {
    fn prepare_connector_confirmation(&mut self, base: &std::path::Path) -> Result<()> {
        if !matches!(&self.phase,Phase::Grant(grant) if grant.step==Step::KeyConnector && crate::key_connector::enrollment::is_new(&grant.token.0))
        {
            self.connector_confirmation = None;
            return Ok(());
        }
        if self.connector_confirmation.is_some() {
            return Ok(());
        }
        self.validate_new_connector(base)?;
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        ensure!(
            !self.organization.is_empty(),
            "Missing Key Connector organization identifier"
        );
        let url = crate::key_connector::user_keys_url(&grant.token.0)?;
        let domain = url
            .host_str()
            .context("Missing Key Connector hostname")?
            .to_owned();
        let details = (|| -> Result<Option<String>> {
            let response = self
                .client
                .get(api_url(
                    &self.endpoints,
                    &[
                        "accounts",
                        "key-connector",
                        "confirmation-details",
                        &self.organization,
                    ],
                )?)
                .bearer_auth(
                    grant.token.0["access_token"]
                        .as_str()
                        .context("Missing SSO bearer")?,
                )
                .send()
                .map_err(reqwest::Error::without_url)?;
            let body = Json(server::response(response)?);
            let name = property(&body.0, "OrganizationName");
            if name.is_null() {
                return Ok(None);
            }
            let name = name
                .as_str()
                .filter(|name| name.len() <= 1024 && !name.chars().any(char::is_control))
                .context("Invalid organization name")?;
            Ok((!name.is_empty()).then(|| name.to_owned()))
        })();
        let organization_name = match details {
            Ok(name) => name,
            Err(error) => {
                eprintln!(
                    "Cannot retrieve Key Connector organization name; using domain confirmation: {error:#}"
                );
                None
            }
        };
        self.control.check()?;
        self.connector_confirmation = Some(KeyConnectorConfirmation {
            domain,
            organization_name,
            url,
            subject: grant.subject.clone(),
            organization: self.organization.clone(),
        });
        Ok(())
    }

    fn validate_new_connector(&mut self, base: &std::path::Path) -> Result<()> {
        self.alive()?;
        let Phase::Grant(grant) = &mut self.phase else {
            anyhow::bail!("Authenticate with SSO first")
        };
        ensure!(
            grant.step == Step::KeyConnector
                && crate::key_connector::enrollment::is_new(&grant.token.0),
            "Key Connector enrollment is unavailable for this account"
        );
        ensure!(
            property(
                property(&grant.token.0, "UserDecryptionOptions"),
                "TrustedDeviceOption"
            )
            .is_null(),
            "Conflicting Key Connector and trusted-device options"
        );
        for field in ["PrivateKey", "AccountKeys"] {
            ensure!(
                property(&grant.token.0, field).is_null(),
                "This account already has encryption keys. Sign in again"
            );
        }
        grant.needs_profile_check = true;
        self.refresh_for_unlock(base)?;
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        for field in ["Key", "PrivateKey", "AccountKeys"] {
            ensure!(
                property(&grant.token.0, field).is_null(),
                "This account already has encryption keys. Sign in again"
            );
        }
        Ok(())
    }

    pub(crate) fn enroll_key_connector(
        &mut self,
        base: &std::path::Path,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<LoginGrant> {
        self.validate_new_connector(base)?;
        let confirmation = self
            .connector_confirmation
            .as_ref()
            .context("Verify the Key Connector domain before continuing")?;
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        let url = crate::key_connector::user_keys_url(&grant.token.0)?;
        ensure!(
            confirmation.url == url
                && confirmation.subject == grant.subject
                && confirmation.organization == self.organization,
            "Key Connector account or domain changed. Sign in again"
        );
        let bearer = grant.token.0["access_token"]
            .as_str()
            .context("Missing SSO bearer")?;
        let response = self
            .client
            .get(api_url(
                &self.endpoints,
                &["organizations", &self.organization, "auto-enroll-status"],
            )?)
            .bearer_auth(bearer)
            .send()
            .map_err(reqwest::Error::without_url)
            .context("Cannot retrieve Key Connector organization")?;
        let organization = Json(server::response(response)?);
        ensure!(
            property(&organization.0, "Id")
                .as_str()
                .is_some_and(|id| !id.is_empty()
                    && id.len() <= 128
                    && !id.chars().any(char::is_control)),
            "Missing Key Connector organization ID"
        );
        self.control.check()?;
        commit.check()?;
        let v2 = self.feature_flags["enable-account-encryption-v2-key-connector-registration"]
            .as_bool()
            == Some(true);
        let keys = crate::key_connector::enrollment::generate(
            &grant.token.0,
            &device::unlock_settings(&grant.token.0)?,
            &grant.email,
            &self.organization,
            v2,
        )?;
        let method = if v2 {
            let exists = self
                .client
                .get(url.clone())
                .bearer_auth(bearer)
                .send()
                .map_err(reqwest::Error::without_url);
            self.control.check()?;
            let exists = match exists {
                Ok(response) => response.status().is_success(),
                Err(error) => {
                    eprintln!(
                        "Cannot inspect Key Connector enrollment; using source new-key POST: {error}"
                    );
                    false
                }
            };
            if exists {
                reqwest::Method::PUT
            } else {
                reqwest::Method::POST
            }
        } else {
            reqwest::Method::POST
        };
        self.control.check()?;
        commit.begin_commit()?;
        let uploaded = self
            .client
            .request(method, url)
            .bearer_auth(bearer)
            .header(reqwest::header::ACCEPT, "application/json")
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/json; charset=utf-8",
            )
            .json(&keys.connector.0)
            .send()
            .map_err(reqwest::Error::without_url)
            .context(
                "Key Connector enrollment could not be completed. Check your connection before retrying",
            );
        if !v2
            && !uploaded
                .as_ref()
                .is_ok_and(|response| response.status().is_success())
        {
            self.control.cancel();
        }
        let response = uploaded?;
        ensure!(
            response.status().is_success(),
            "Key Connector rejected enrollment ({}). Check the error before retrying",
            response.status()
        );
        let invite =
            self.feature_flags["pm-34429-invite-link-auto-confirm"].as_bool() == Some(true);
        let body = if invite {
            Json(json!({"keyConnectorKeys":keys.request.0,"acceptOrganizationInvite":true}))
        } else {
            Json(keys.request.0.clone())
        };
        let path = if invite {
            "/sso-jit-provision-finish/key-connector"
        } else {
            "/accounts/set-key-connector-key"
        };
        let response = self.client.post(format!("{}{path}",self.endpoints.api)).bearer_auth(bearer).json(&body.0)
            .send().map_err(reqwest::Error::without_url)
            .context("The connector key was sent, but account enrollment could not be confirmed. Check your connection before retrying")?;
        ensure!(
            response.status().is_success(),
            "The connector key was sent, but account enrollment failed ({}). Check the error before retrying",
            response.status()
        );
        self.connector_confirmation = None;
        // The server answers with its own shape of the account keys, which later checks compare.
        let profile = Json(server::response(self.setup_request(
            reqwest::Method::GET,
            &["accounts", "profile"],
            None,
        )?)?);
        let expected = keys.private.as_deref().or_else(|| {
            keys.account_keys.as_ref()?["publicKeyEncryptionKeyPair"]["wrappedPrivateKey"].as_str()
        });
        let nested = property(
            property(
                property(&profile.0, "AccountKeys"),
                "PublicKeyEncryptionKeyPair",
            ),
            "WrappedPrivateKey",
        );
        ensure!(
            expected.is_some()
                && (nested.as_str() == expected
                    || (keys.private.is_some()
                        && nested.is_null()
                        && property(&profile.0, "PrivateKey").as_str() == expected)),
            "Enrolled account keys changed. Sign in again"
        );
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        grant.token.0["Key"] = keys.wrapped.into();
        for name in ["PrivateKey", "AccountKeys"] {
            grant.token.0[name] = property(&profile.0, name).clone();
        }
        grant.token.0["ApiUseKeyConnector"] = true.into();
        grant.needs_profile_check = true;
        self.refresh_for_unlock(base)?;
        self.finish_connector_key(keys.user, base, commit)
    }
    pub(crate) fn is_connector(&self) -> bool {
        matches!(&self.phase,Phase::Grant(grant) if grant.step==Step::KeyConnector && crate::key_connector::eligible(&grant.token.0))
    }
    pub(crate) fn try_key_connector(
        &mut self,
        base: &std::path::Path,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<Option<LoginGrant>> {
        self.prepare_connector_confirmation(base)?;
        if !self.is_connector() {
            return Ok(None);
        }
        self.unlock_key_connector(base, commit).map(Some)
    }
    pub(crate) fn unlock_key_connector(
        &mut self,
        base: &std::path::Path,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<LoginGrant> {
        self.alive()?;
        ensure!(
            self.is_connector(),
            "This account requires Key Connector enrollment or migration before it can unlock"
        );
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        ensure!(
            property(
                property(&grant.token.0, "UserDecryptionOptions"),
                "TrustedDeviceOption"
            )
            .is_null(),
            "Conflicting Key Connector and trusted-device options"
        );
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        grant.needs_profile_check = true;
        self.refresh_for_unlock(base)?;
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        let key = crate::key_connector::unlock(&self.client, &grant.token.0, &self.control)?;
        self.control.check()?;
        self.finish_connector_key(key, base, commit)
    }
    pub(super) fn finish_connector_key(
        &mut self,
        key: Zeroizing<Vec<u8>>,
        base: &std::path::Path,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<LoginGrant> {
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        let result = Session::from_connector_key(
            self.client.clone(),
            self.endpoints.clone(),
            &grant.email,
            super::device::unlock_settings(&grant.token.0)?,
            LoginToken {
                method: LoginMethod::Sso,
                reply: grant.reply_for_unlock()?,
                required_policy: None,
                feature_flags: self.feature_flags.clone(),
            },
            key,
            &grant.subject,
        )?;
        self.finish_unlocked(result, base, commit)
    }
}
