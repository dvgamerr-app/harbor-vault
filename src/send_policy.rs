//! Account-scoped Send policy facts retained from authenticated Sync.
use crate::{
    organizations::{Organization, Role, Status},
    password_prelogin::property,
};
use anyhow::{Context, Result, ensure};
use bitwarden_api_api::models::PolicyType;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Content kinds supported by the source Send service.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Encrypted text content.
    Text,
    /// An encrypted uploaded file.
    File,
    /// A sealed copy of a vault item.
    Item,
}
impl Kind {
    fn parse(value: &Value) -> Result<Self> {
        match value.as_u64() {
            Some(0) => Ok(Self::Text),
            Some(1) => Ok(Self::File),
            Some(2) => Ok(Self::Item),
            _ => anyhow::bail!("Unsupported Send content type"),
        }
    }
}

/// Authentication choices required by the first applicable Send Controls policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Authentication {
    /// Any authentication choice is permitted.
    #[default]
    Any,
    /// A password is required.
    Password,
    /// Recipient email verification is required.
    Email,
}

/// Current policy metadata; operations must still validate their own inputs and entitlements.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    /// Whether legacy Disable Send or current Send Controls prevents writes.
    pub disabled: bool,
    /// Whether the sender may hide their email address.
    pub hide_email_allowed: bool,
    /// Types that every restricting policy allows. Without a common type, `disabled` is set instead.
    pub allowed_types: Vec<Kind>,
    /// Source Share Item checks every applicable Send Controls record independently.
    pub item_sharing_allowed: bool,
    /// First applicable authentication restriction.
    pub authentication: Authentication,
    /// First nonempty domain policy, normalized with the source comma/trim/lowercase rules.
    pub allowed_domains: Option<Vec<String>>,
    /// First explicit deletion-duration policy, in hours.
    pub deletion_hours: Option<u32>,
    /// Organization responsible for the selected deletion-duration policy.
    pub deletion_organization: Option<String>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            disabled: false,
            hide_email_allowed: true,
            allowed_types: vec![Kind::Text, Kind::File, Kind::Item],
            item_sharing_allowed: true,
            authentication: Authentication::Any,
            allowed_domains: None,
            deletion_hours: None,
            deletion_organization: None,
        }
    }
}
impl Options {
    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            !self.allowed_types.is_empty() && self.allowed_types.len() <= 3,
            "Invalid cached Send content types"
        );
        for (index, kind) in self.allowed_types.iter().enumerate() {
            ensure!(
                !self.allowed_types[..index].contains(kind),
                "Duplicate cached Send content type"
            );
        }
        ensure!(
            self.deletion_hours.is_some() == self.deletion_organization.is_some(),
            "Incomplete cached Send deletion policy"
        );
        if let Some(id) = &self.deletion_organization {
            let _: bitwarden_core::OrganizationId = id
                .parse()
                .context("Invalid cached Send policy organization")?;
        }
        if let Some(domains) = &self.allowed_domains {
            ensure!(
                domains.iter().all(|d| !d.is_empty()
                    && d.trim_matches(crate::search::whitespace) == d
                    && d.to_lowercase() == *d
                    && !d.contains(',')),
                "Invalid cached Send domain policy"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum State {
    Unavailable { reason: String },
    Ready(Options),
}
impl State {
    pub(crate) fn from_sync(sync: &Value, organizations: &BTreeMap<String, Organization>) -> Self {
        match parse(sync, organizations) {
            Ok(options) => Self::Ready(options),
            Err(error) => Self::Unavailable {
                reason: format!("{error:#}"),
            },
        }
    }
    pub(crate) fn options(&self) -> Result<Options> {
        match self {
            Self::Ready(options) => {
                options.validate()?;
                Ok(options.clone())
            }
            Self::Unavailable { reason } => anyhow::bail!("Sync to check Send policies: {reason}"),
        }
    }
    pub(crate) fn validate(&self) -> Result<()> {
        match self {
            Self::Ready(options) => options.validate(),
            Self::Unavailable { reason } => {
                ensure!(
                    !reason.is_empty() && reason.len() <= 1024,
                    "Invalid cached Send policy failure"
                );
                Ok(())
            }
        }
    }
}

fn flag(data: &Value, name: &str) -> Result<bool> {
    let value = property(data, name);
    if value.is_null() {
        Ok(false)
    } else {
        value.as_bool().context("Invalid Send policy flag")
    }
}

fn parse(sync: &Value, organizations: &BTreeMap<String, Organization>) -> Result<Options> {
    let policies = crate::restrictions::policies(sync).context("Missing Send policy inventory")?;
    let mut records = Vec::new();
    let mut enforcement = BTreeMap::new();
    for policy in policies {
        let number = property(policy, "Type")
            .as_i64()
            .context("Invalid policy type")?;
        let kind = serde_json::from_value::<PolicyType>(property(policy, "Type").clone())?;
        ensure!(
            !matches!(kind, PolicyType::__Unknown(_)),
            "Unknown policy type; refresh the application"
        );
        if !matches!(
            kind,
            PolicyType::DisableSend | PolicyType::SendOptions | PolicyType::SendControls
        ) {
            continue;
        }
        let _: bitwarden_core::OrganizationId = property(policy, "Id")
            .as_str()
            .context("Missing Send policy ID")?
            .parse()
            .context("Invalid Send policy ID")?;
        let id = property(policy, "OrganizationId")
            .as_str()
            .context("Missing Send policy organization")?
            .parse::<bitwarden_core::OrganizationId>()
            .context("Invalid Send policy organization")?
            .to_string();
        let enabled = property(policy, "Enabled")
            .as_bool()
            .context("Invalid Send policy enabled flag")?;
        let applicable = match organizations.get(&id) {
            None => true,
            Some(org) => {
                ensure!(
                    org.creation_context_known(),
                    "Incomplete organization Send policy context"
                );
                if !org.is_provider_user
                    && !matches!(org.status, Some(Status::Accepted | Status::Confirmed))
                {
                    // The source omits these organizations from SDK context, which defaults to enforcement.
                    true
                } else {
                    org.enabled
                        && org.use_policies == Some(true)
                        && !org.is_provider_user
                        && matches!(org.status, Some(Status::Accepted | Status::Confirmed))
                        && matches!(org.role, Some(Role::User | Role::Custom))
                }
            }
        };
        // The SDK's organization decision map retains the last decision for duplicate records.
        enforcement.insert((id.clone(), number), enabled && applicable);
        records.push((id, number, kind, property(policy, "Data")));
    }
    let mut options = Options::default();
    let mut allowed: Option<Vec<Kind>> = None;
    let mut authentication_set = false;
    for (id, number, kind, data) in records {
        if enforcement.get(&(id.clone(), number)) != Some(&true) {
            continue;
        }
        if kind == PolicyType::DisableSend {
            options.disabled = true;
            continue;
        }
        ensure!(
            data.is_null() || data.is_object(),
            "Invalid Send policy data"
        );
        if flag(data, "DisableHideEmail")? {
            options.hide_email_allowed = false;
        }
        if kind != PolicyType::SendControls {
            continue;
        }
        if flag(data, "DisableSend")? {
            options.disabled = true;
            options.item_sharing_allowed = false;
        }
        let types = property(data, "AllowedSendTypes");
        if !types.is_null() {
            let types = types.as_array().context("Invalid allowed Send types")?;
            let types = types.iter().map(Kind::parse).collect::<Result<Vec<_>>>()?;
            options.item_sharing_allowed &= types.contains(&Kind::Item);
            allowed
                .get_or_insert_with(|| options.allowed_types.clone())
                .retain(|kind| types.contains(kind));
        }
        let who = property(data, "WhoCanAccess");
        if !who.is_null() {
            let auth = match who.as_u64() {
                Some(0) => Authentication::Any,
                Some(1) => Authentication::Password,
                Some(2) => Authentication::Email,
                _ => anyhow::bail!("Invalid Send authentication policy"),
            };
            if auth == Authentication::Password {
                options.item_sharing_allowed = false;
            }
            if !authentication_set {
                options.authentication = auth;
                authentication_set = true;
            }
        }
        let domains = property(data, "AllowedDomains");
        if !domains.is_null() {
            let raw = domains.as_str().context("Invalid Send recipient domains")?;
            if options.allowed_domains.is_none() && !raw.is_empty() {
                options.allowed_domains = Some(
                    raw.split(',')
                        .map(|s| s.trim_matches(crate::search::whitespace).to_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect(),
                );
            }
        }
        let hours = property(data, "DeletionHours");
        if !hours.is_null() {
            let hours = u32::try_from(hours.as_u64().context("Invalid Send deletion duration")?)
                .context("Send deletion duration overflows")?;
            if options.deletion_hours.is_none() {
                options.deletion_hours = Some(hours);
                options.deletion_organization = Some(id);
            }
        }
    }
    match allowed {
        Some(types) if types.is_empty() => options.disabled = true,
        Some(types) => options.allowed_types = types,
        None => {}
    }
    options.validate()?;
    Ok(options)
}
