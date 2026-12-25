//! Restricts an SSO-unlocked account until its source Key Connector conversion is resolved.
use super::*;
use crate::key_connector::migration::Organization;
use bitwarden_api_key_connector::models::user_key_response_model::UserKeyResponseModel;
use bitwarden_crypto::KeyConnectorKey;
use std::path::Path;

/// Public migration-page metadata; no vault data, key or bearer is exposed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectorMigrationView {
    pub organization: String,
    pub domain: String,
    pub confirm_leave: bool,
    pub leave_needs_sync: bool,
}

pub(super) struct Migration {
    organization: Organization,
    session: Box<Session>,
    confirm_leave: bool,
    left: bool,
}
impl Migration {
    pub(super) fn view(&self) -> ConnectorMigrationView {
        ConnectorMigrationView {
            organization: self.organization.name.clone(),
            domain: self
                .organization
                .upload
                .host_str()
                .unwrap_or_default()
                .into(),
            confirm_leave: self.confirm_leave,
            leave_needs_sync: self.left,
        }
    }
}

impl Pending {
    fn migration_organization(
        &mut self,
        session: &mut Session,
        update: bool,
    ) -> Result<Option<Organization>> {
        self.alive()?;
        let Phase::Grant(grant) = &mut self.phase else {
            anyhow::bail!("Authenticate with SSO first")
        };
        grant.needs_profile_check = true;
        self.refresh_for_unlock(
            self.checkpoint_base
                .clone()
                .as_deref()
                .context("Missing SSO checkpoint")?,
        )?;
        let Phase::Grant(grant) = &self.phase else {
            unreachable!()
        };
        let response = self
            .client
            .get(format!("{}/sync?excludeDomains=true", self.endpoints.api))
            .bearer_auth(
                grant.token.0["access_token"]
                    .as_str()
                    .context("Missing SSO bearer")?,
            )
            .send()
            .map_err(reqwest::Error::without_url)
            .context("Cannot Sync Key Connector organization")?;
        let sync = Json(server::response(response)?);
        self.control.check()?;
        let organization = Organization::from_sync(&sync.0)?;
        if organization.is_some() || update {
            session.sso_migration_sync(&sync.0, &grant.reply_for_unlock()?.0, &grant.subject)?;
        }
        Ok(organization)
    }

    pub(crate) fn stage_connector_migration(
        &mut self,
        mut session: Box<Session>,
    ) -> Result<Option<Box<Session>>> {
        if self.is_connector() {
            return Ok(Some(session));
        }
        let organization = self.migration_organization(&mut session, false)?;
        let Some(organization) = organization else {
            return Ok(Some(session));
        };
        if let Phase::Grant(grant) = &mut self.phase {
            grant.approval = None;
            grant.approved_key = None;
        }
        self.migration = Some(Migration {
            organization,
            session,
            confirm_leave: false,
            left: false,
        });
        Ok(None)
    }

    pub(crate) fn set_migration_leave(&mut self, confirmed: bool) -> Result<()> {
        self.alive()?;
        let migration = self
            .migration
            .as_mut()
            .context("No Key Connector migration is pending")?;
        ensure!(!migration.left, "Finish syncing the organization departure");
        migration.confirm_leave = confirmed;
        Ok(())
    }

    pub(crate) fn migrate_connector(
        &mut self,
        base: &Path,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<LoginGrant> {
        let mut migration = self
            .migration
            .take()
            .context("Verify the organization and domain first")?;
        let result = (|| {
            ensure!(
                !migration.confirm_leave && !migration.left,
                "Cancel the organization leave confirmation first"
            );
            commit.check()?;
            let current = self.migration_organization(&mut migration.session, true)?;
            ensure!(
                current.as_ref() == Some(&migration.organization),
                "Key Connector organization or domain changed. Sign in again"
            );
            let (connector, wrapped) = migration.session.wrap_connector_migration()?;
            let Phase::Grant(grant) = &self.phase else {
                unreachable!()
            };
            let bearer = grant.token.0["access_token"]
                .as_str()
                .context("Missing SSO bearer")?;
            // Migration parses GET data; registration's status-only existence check is different.
            let existing = (|| -> Result<()> {
                let response = self
                    .client
                    .get(migration.organization.upload.clone())
                    .bearer_auth(bearer)
                    .send()
                    .map_err(reqwest::Error::without_url)?;
                let value = Json(server::response(response)?);
                let model: UserKeyResponseModel = serde_json::from_value(value.0.clone())?;
                KeyConnectorKey::try_from(model)?;
                Ok(())
            })();
            let existing = match existing {
                Ok(()) => true,
                Err(error) => {
                    eprintln!(
                        "Cannot read existing Key Connector key; using source migration POST: {error:#}"
                    );
                    false
                }
            };
            self.control.check()?;
            commit.begin_commit()?;
            // A crash after server acceptance must not leave the old password cache usable.
            crate::server_cache::require_password_change(base, &self.endpoints, &grant.email)?;
            let response = self
                .client
                .request(
                    if existing {
                        reqwest::Method::PUT
                    } else {
                        reqwest::Method::POST
                    },
                    migration.organization.upload.clone(),
                )
                .bearer_auth(bearer)
                .json(&connector.0)
                .send()
                .map_err(reqwest::Error::without_url)
                .context("Cannot upload Key Connector migration key")?;
            ensure!(
                response.status().is_success(),
                "Key Connector rejected migration ({})",
                response.status()
            );
            let response = self
                .client
                .post(format!(
                    "{}/accounts/key-connector/enroll",
                    self.endpoints.api
                ))
                .bearer_auth(bearer)
                .json(&json!({"keyConnectorKeyWrappedUserKey":wrapped}))
                .send()
                .map_err(reqwest::Error::without_url)
                .context("Cannot confirm Key Connector migration; sign in again")?;
            ensure!(
                response.status().is_success(),
                "Account migration failed ({}); sign in again",
                response.status()
            );
            crate::server_cache::forget_password_account(base, &self.endpoints, &grant.email)?;
            self.forget_checkpoint(base)?;
            let Phase::Grant(grant) = &mut self.phase else {
                unreachable!()
            };
            grant.token.0["Key"] = wrapped.into();
            grant.token.0["ApiUseKeyConnector"] = true.into();
            grant.token.0["UserDecryptionOptions"] = json!({"HasMasterPassword":false,"KeyConnectorOption":{"KeyConnectorUrl":migration.organization.connector}});
            grant.has_master_password = false;
            grant.step = Step::KeyConnector;
            grant.approval = None;
            grant.approved_key = None;
            grant.trust = None;
            grant.trust_choice = Some(DeviceTrustChoice::NotThisDevice);
            grant.needs_profile_check = true;
            self.refresh_for_unlock(base)?;
            self.store = migration.session.take_remembered_device();
            self.finish_connector_key(migration.session.copy_account_key(), base, commit)
        })();
        if result.is_err() && !commit.is_committed() {
            // Nothing was sent, so the account keeps its local data and can try again.
            self.migration = Some(migration);
            return result;
        }
        if result.is_err() {
            self.control.cancel();
            let cache = crate::server_cache::forget_account(
                base,
                &self.endpoints,
                &migration.session.saved_account()?.email,
            );
            let checkpoint = self.forget_checkpoint(base);
            let errors: Vec<_> = [cache, checkpoint]
                .into_iter()
                .filter_map(Result::err)
                .map(|error| format!("{error:#}"))
                .collect();
            if !errors.is_empty() {
                return result.context(format!(
                    "Account signed out but local migration cleanup failed: {}",
                    errors.join("; ")
                ));
            }
        }
        result
    }

    pub(crate) fn leave_connector_organization(
        &mut self,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<LoginGrant> {
        let mut migration = self
            .migration
            .take()
            .context("No Key Connector migration is pending")?;
        let result = (|| {
            ensure!(
                migration.confirm_leave,
                "Confirm Leave now before leaving the organization"
            );
            self.alive()?;
            commit.check()?;
            if !migration.left {
                let current = self.migration_organization(&mut migration.session, true)?;
                ensure!(
                    current.as_ref() == Some(&migration.organization),
                    "Organization changed; review it before leaving"
                );
                let Phase::Grant(grant) = &self.phase else {
                    unreachable!()
                };
                commit.begin_commit()?;
                let response = self
                    .client
                    .post(super::connector::api_url(
                        &self.endpoints,
                        &["organizations", &migration.organization.id, "leave"],
                    )?)
                    .bearer_auth(
                        grant.token.0["access_token"]
                            .as_str()
                            .context("Missing SSO bearer")?,
                    )
                    .send()
                    .map_err(reqwest::Error::without_url)
                    .context("Cannot leave organization")?;
                ensure!(
                    response.status().is_success(),
                    "Organization leave failed ({})",
                    response.status()
                );
                migration.left = true;
            }
            self.migration_organization(&mut migration.session, true)?;
            Ok(())
        })();
        match result {
            Ok(()) => Ok(LoginGrant::Vault(migration.session)),
            Err(error) => {
                if !migration.left {
                    migration.confirm_leave = false;
                }
                self.migration = Some(migration);
                Err(error)
            }
        }
    }
}
