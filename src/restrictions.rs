//! Source policy selection and item-type visibility, separate from cipher authorization.
use crate::{
    organizations::{Organization, Status},
    password_prelogin::property,
};
use bitwarden_api_api::models::{CipherType, PolicyType};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn policies(sync: &Value) -> Option<Vec<&Value>> {
    let current = property(sync, "PoliciesNew");
    let legacy = property(sync, "Policies");
    let source = if !current.is_null() {
        let rows = current.as_array()?;
        if rows.is_empty() { legacy } else { current }
    } else {
        legacy
    };
    if source.is_null() {
        return Some(Vec::new());
    }
    let mut rows: Vec<(String, &Value)> = Vec::new();
    let mut positions: BTreeMap<String, usize> = BTreeMap::new();
    for row in source.as_array()? {
        let id = property(row, "Id")
            .as_str()?
            .parse::<bitwarden_core::OrganizationId>()
            .ok()?
            .to_string();
        if let Some(index) = positions.get(&id) {
            rows[*index].1 = row;
        } else {
            positions.insert(id.clone(), rows.len());
            rows.push((id, row));
        }
    }
    Some(rows.into_iter().map(|(_, row)| row).collect())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum ViewPolicy {
    Unavailable,
    Ready {
        allow_view: BTreeMap<u64, Vec<String>>,
    },
}
impl ViewPolicy {
    pub(crate) fn from_sync(
        sync: &Value,
        organizations: &BTreeMap<String, Organization>,
    ) -> Option<Self> {
        let mut active = Vec::new();
        let mut union = BTreeSet::new();
        for policy in policies(sync)? {
            if property(policy, "Enabled").as_bool() != Some(true)
                || serde_json::from_value::<PolicyType>(property(policy, "Type").clone()).ok()?
                    != PolicyType::RestrictedItemTypesPolicy
            {
                continue;
            }
            let owner = property(policy, "OrganizationId")
                .as_str()?
                .parse::<bitwarden_core::OrganizationId>()
                .ok()?
                .to_string();
            if !organizations.get(&owner).is_some_and(|org| {
                org.enabled
                    && org.use_policies == Some(true)
                    && !org.is_provider_user
                    && matches!(org.status, Some(Status::Accepted | Status::Confirmed))
            }) {
                continue;
            }
            let data = property(policy, "Data");
            let mut types = BTreeSet::new();
            if data.is_null() {
                types.insert(u64::try_from(CipherType::Card.as_i64()).ok()?);
            } else {
                for kind in data.as_array()? {
                    let kind = kind.as_u64()?;
                    if !(1..=u64::from(u8::MAX)).contains(&kind) {
                        return None;
                    }
                    types.insert(kind);
                }
            }
            union.extend(types.iter().copied());
            active.push((owner, types));
        }
        let allow_view = union
            .into_iter()
            .map(|kind| {
                let owners = organizations
                    .values()
                    .filter(|org| org.status == Some(Status::Confirmed) || org.is_provider_user)
                    .filter(|org| {
                        active
                            .iter()
                            .find(|(owner, _)| owner == &org.id)
                            .is_none_or(|(_, types)| !types.contains(&kind))
                    })
                    .map(|org| org.id.clone())
                    .collect();
                (kind, owners)
            })
            .collect();
        Some(Self::Ready { allow_view })
    }

    pub(crate) fn types(&self) -> Option<Vec<u64>> {
        match self {
            Self::Ready { allow_view } => Some(allow_view.keys().copied().collect()),
            Self::Unavailable => None,
        }
    }

    pub(crate) fn permits(&self, kind: crate::vault::Kind, owner: &Value) -> bool {
        match self {
            Self::Unavailable => false,
            Self::Ready { allow_view } => allow_view
                .get(&crate::creation::cipher_type(kind))
                .is_none_or(|owners| {
                    owner
                        .as_str()
                        .and_then(|id| id.parse::<bitwarden_core::OrganizationId>().ok())
                        .is_some_and(|id| owners.contains(&id.to_string()))
                }),
        }
    }

    pub(crate) fn shows_type(&self, kind: crate::vault::Kind) -> bool {
        match self {
            Self::Unavailable => false,
            Self::Ready { allow_view } => allow_view
                .get(&crate::creation::cipher_type(kind))
                .is_none_or(|owners| !owners.is_empty()),
        }
    }
}
