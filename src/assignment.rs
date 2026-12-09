//! Collection assignment choices; submission always rechecks the current account.
use crate::creation::OrganizationChoice;

/// The source desktop's distinct item and selection dialog contexts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Item,
    Selection { active_collection: Option<String> },
}

impl Origin {
    pub(crate) fn active_collection(&self) -> anyhow::Result<Option<String>> {
        use anyhow::Context;
        match self {
            Self::Item => Ok(None),
            Self::Selection { active_collection } => active_collection
                .as_deref()
                .map(|id| {
                    id.parse::<bitwarden_core::OrganizationId>()
                        .map(|id| id.to_string())
                        .context("Invalid active collection UUID")
                })
                .transpose(),
        }
    }
}

/// An organization and the collections explicitly chosen for assignment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub organization_id: String,
    pub collection_ids: Vec<String>,
}

/// Display choices only; possession of this snapshot grants no write permission.
#[derive(Clone, Debug)]
pub struct Options {
    pub organizations: Vec<OrganizationChoice>,
    pub owner: Option<String>,
    pub selected: Vec<String>,
    pub personal_count: usize,
    pub locked_collections: Vec<String>,
}
