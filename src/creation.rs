//! Creation destinations and the source individual-vault ownership policy.
use crate::{
    organizations::{Organization, Role, Status},
    password_prelogin::property,
};
use bitwarden_api_api::models::PolicyType;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) fn cipher_type(kind: crate::vault::Kind) -> u64 {
    use crate::vault::Kind;
    match kind {
        Kind::Login => 1,
        Kind::Note => 2,
        Kind::Card => 3,
        Kind::Identity => 4,
        Kind::Ssh => 5,
        Kind::BankAccount => 6,
        Kind::DriversLicense => 7,
        Kind::Passport => 8,
        Kind::Passkey => 0,
    }
}

/// A new item's owner and its explicitly selected organization collections.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Destination {
    #[default]
    Personal,
    Organization {
        organization_id: String,
        collection_ids: Vec<String>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum PolicyState {
    #[default]
    Unknown,
    Unavailable,
    Ready {
        personal_allowed: bool,
    },
}
impl PolicyState {
    pub(crate) fn from_sync(sync: &Value, organizations: &BTreeMap<String, Organization>) -> Self {
        let Some(policies) = crate::restrictions::policies(sync) else {
            return Self::Unavailable;
        };
        if organizations
            .values()
            .any(|org| !org.creation_context_known())
        {
            return Self::Unknown;
        }
        let mut personal_allowed = true;
        for policy in policies {
            let valid_id = |value: &Value| {
                value
                    .as_str()
                    .and_then(|id| id.parse::<bitwarden_core::OrganizationId>().ok())
            };
            if valid_id(property(policy, "Id")).is_none() {
                return Self::Unavailable;
            }
            let Some(organization_id) = valid_id(property(policy, "OrganizationId")) else {
                return Self::Unavailable;
            };
            if property(policy, "Type").as_i64().is_none() {
                return Self::Unavailable;
            }
            let Ok(kind) = serde_json::from_value::<PolicyType>(property(policy, "Type").clone())
            else {
                return Self::Unavailable;
            };
            if matches!(kind, PolicyType::__Unknown(_)) {
                return Self::Unavailable;
            }
            let Some(enabled) = property(policy, "Enabled").as_bool() else {
                return Self::Unavailable;
            };
            if enabled
                && kind == PolicyType::OrganizationDataOwnership
                && organizations
                    .get(&organization_id.to_string())
                    .is_some_and(|org| {
                        org.enabled
                            && org.use_policies == Some(true)
                            && !org.is_provider_user
                            && matches!(org.status, Some(Status::Accepted | Status::Confirmed))
                            && matches!(org.role, Some(Role::User | Role::Custom))
                    })
            {
                personal_allowed = false;
            }
        }
        Self::Ready { personal_allowed }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MigrationCandidate {
    pub organization_id: String,
    pub revision_millis: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum MigrationPolicy {
    Unavailable,
    Ready {
        candidate: Option<MigrationCandidate>,
    },
}
impl MigrationPolicy {
    pub(crate) fn from_sync(sync: &Value, organizations: &BTreeMap<String, Organization>) -> Self {
        let parse = || -> Option<Option<MigrationCandidate>> {
            if organizations
                .values()
                .any(|org| !org.creation_context_known())
            {
                return None;
            }
            let mut candidate: Option<MigrationCandidate> = None;
            for policy in crate::restrictions::policies(sync)? {
                if !property(policy, "Enabled").as_bool()?
                    || serde_json::from_value::<PolicyType>(property(policy, "Type").clone())
                        .ok()?
                        != PolicyType::OrganizationDataOwnership
                    || property(property(policy, "Data"), "EnableIndividualItemsTransfer").as_bool()
                        != Some(true)
                {
                    continue;
                }
                let organization_id = property(policy, "OrganizationId")
                    .as_str()?
                    .parse::<bitwarden_core::OrganizationId>()
                    .ok()?
                    .to_string();
                if organizations.get(&organization_id).is_some_and(|org| {
                    !org.enabled
                        || org.use_policies != Some(true)
                        || org.is_provider_user
                        || !matches!(org.status, Some(Status::Accepted | Status::Confirmed))
                        || !matches!(org.role, Some(Role::User | Role::Custom))
                }) {
                    continue;
                }
                let revision_millis = chrono::DateTime::parse_from_rfc3339(
                    property(policy, "RevisionDate").as_str()?,
                )
                .ok()?
                .timestamp_millis();
                // Stable source sorting retains the first policy when millisecond dates tie.
                if candidate
                    .as_ref()
                    .is_none_or(|old| revision_millis < old.revision_millis)
                {
                    candidate = Some(MigrationCandidate {
                        organization_id,
                        revision_millis,
                    });
                }
            }
            Some(candidate)
        };
        match parse() {
            Some(candidate) => Self::Ready { candidate },
            None => Self::Unavailable,
        }
    }
}

/// Read-only enforcement context; this snapshot grants no transfer or membership authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MigrationInfo {
    pub account_id: String,
    pub organization_id: String,
    pub organization_name: String,
    pub default_collection_id: Option<String>,
    pub personal_item_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Metadata {
    pub policy: PolicyState,
    pub collection_order: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restricted_types: Option<Vec<u64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_policy: Option<crate::restrictions::ViewPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration_policy: Option<MigrationPolicy>,
}

#[derive(Clone, Debug)]
pub struct CollectionChoice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Clone, Debug)]
pub struct OrganizationChoice {
    pub id: String,
    pub name: String,
    pub collections: Vec<CollectionChoice>,
}
impl OrganizationChoice {
    /// Source selection order: the sole option, valid prefill, then policy default.
    pub fn initial_collections(&self, prefill: &[String], personal_allowed: bool) -> Vec<String> {
        if self.collections.len() == 1 {
            return vec![self.collections[0].id.clone()];
        }
        if !prefill.is_empty() {
            return self
                .collections
                .iter()
                .filter(|collection| prefill.contains(&collection.id))
                .map(|collection| collection.id.clone())
                .collect();
        }
        if !personal_allowed {
            return self
                .collections
                .iter()
                .find(|collection| collection.is_default)
                .map(|collection| vec![collection.id.clone()])
                .unwrap_or_default();
        }
        Vec::new()
    }
}

/// Form choices only; the server controller rechecks the current directory on Save.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub ready: bool,
    pub personal_allowed: bool,
    pub organizations: Vec<OrganizationChoice>,
    pub notice: Option<&'static str>,
    pub restricted_types: Vec<u64>,
}

/// Clone form defaults; current source and destination permissions are rechecked on Save.
#[derive(Clone, Debug)]
pub struct CloneOptions {
    pub options: Options,
    pub initial: Destination,
}
impl Options {
    pub fn allows_kind(&self, kind: crate::vault::Kind) -> bool {
        self.ready && !self.restricted_types.contains(&cipher_type(kind))
    }
    pub(crate) fn local() -> Self {
        Self {
            ready: true,
            personal_allowed: true,
            ..Self::default()
        }
    }
}
