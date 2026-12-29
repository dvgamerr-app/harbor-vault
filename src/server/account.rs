//! The signed-in account itself: its fingerprint phrase, devices, password and deletion.
use super::*;
use crate::{account_page::Device, password_prelogin::property, vault_transfer::Json};

impl Session {
    /// The phrase that identifies this account to the people it shares with.
    pub(crate) fn fingerprint_phrase(&self) -> Result<String> {
        let keys = self
            .organization_keys
            .as_ref()
            .context("The account keys are unavailable; sync again")?;
        let subject = keys
            .subject()
            .context("The account identity is unavailable; sync again")?;
        let public = keys.public_key(&self.key)?.to_der()?;
        let digest =
            bitwarden_crypto::SpkiPublicKeyBytes::from(Sha256::digest(public.as_ref()).to_vec());
        Ok(bitwarden_crypto::fingerprint(subject, &digest)?)
    }

    pub(crate) fn devices(&mut self) -> Result<Vec<Device>> {
        let reply = Json(self.request(Method::GET, "/devices", None)?);
        let current = device_id()?;
        let mut devices = property(&reply.0, "Data")
            .as_array()
            .context("Invalid device list")?
            .iter()
            .map(|row| Device::from_wire(row, &current))
            .collect::<Result<Vec<_>>>()?;
        devices.sort_by_key(Device::order);
        Ok(devices)
    }

    fn cached_password(&self) -> Option<&crate::server_cache::Cache> {
        self.cache.as_ref().filter(|cache| cache.has_password())
    }

    pub(crate) fn has_master_password(&self) -> bool {
        self.cached_password().is_some()
    }

    /// Prepares a password update that outlives this session.
    pub(crate) fn change_password(&mut self) -> Result<crate::password_change::Pending> {
        ensure!(
            self.has_master_password(),
            "This account has no master password to change"
        );
        let sync = Json(self.request(Method::GET, "/sync?excludeDomains=true", None)?);
        let email = required(property(&sync.0, "Profile"), "email")?.to_owned();
        ensure!(
            email.trim().to_lowercase() == self.email,
            "The account email changed. Sign out, then sign in again"
        );
        let proof = self
            .cache
            .clone()
            .context("Master-password verification is unavailable for this session")?;
        crate::password_change::Pending::voluntary(crate::password_change::VoluntaryContext {
            client: self.client.clone(),
            endpoints: self.endpoints.clone(),
            email,
            sync,
            key: self.key.clone(),
            access: self.access.clone(),
            expires: self.expires,
            proof,
        })
    }

    /// Whether the account owns organizations that are deleted with it.
    ///
    /// # Errors
    /// Refuses an account that an organization claimed, or that owns a paid organization.
    pub(crate) fn check_deletion(&mut self) -> Result<bool> {
        let profile = Json(self.request(Method::GET, "/accounts/profile", None)?);
        let organizations = property(&profile.0, "Organizations");
        let organizations = match organizations {
            Value::Null => &[],
            rows => rows
                .as_array()
                .context("Invalid organization list")?
                .as_slice(),
        };
        ensure!(
            !organizations
                .iter()
                .any(|row| property(row, "UserIsClaimedByOrganization").as_bool() == Some(true)),
            "Cannot delete account. Your account is owned by an organization. Contact your organization administrator for additional details"
        );
        let mut owned = organizations.iter().filter(|row| {
            property(row, "Type").as_u64() == Some(0) && property(row, "Status").as_i64() == Some(2)
        });
        let owns = owned.clone().next().is_some();
        ensure!(
            owned.all(|row| property(row, "ProductTierType").as_u64() == Some(0)),
            "You cannot delete your account while you are the owner of an organization. Transfer ownership or delete the organization first"
        );
        Ok(owns)
    }

    /// Emails a code that replaces the password of an account without one.
    pub(crate) fn send_deletion_code(&mut self) -> Result<()> {
        self.request(Method::POST, "/accounts/request-otp", None)?;
        Ok(())
    }

    pub(crate) fn delete_account(&mut self, secret: &str) -> Result<()> {
        let body = Json(match self.cached_password() {
            Some(cache) => {
                json!({"masterPasswordHash": cache.authentication_hash(secret)?.as_str()})
            }
            None => {
                ensure!(!secret.is_empty(), "Enter the code from your email");
                json!({"otp": secret})
            }
        });
        self.request(Method::DELETE, "/accounts", Some(&body.0))?;
        Ok(())
    }
}
