//! Source individual-vault organization and collection metadata and permissions.
use crate::{password_prelogin::property, server_org::KeyContext};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Navigation only; scope membership never grants permission to read or mutate an item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum VaultScope {
    #[default]
    All,
    Personal,
    Organization(String),
    Collection {
        organization_id: String,
        collection_id: String,
    },
}

#[derive(Clone)]
struct Location {
    organization_id: Option<String>,
    collection_ids: Vec<String>,
}

/// Snapshot of navigation labels and direct cipher membership for the open account.
#[derive(Clone, Default)]
pub struct ScopeDirectory {
    pub organizations: Vec<Organization>,
    pub collections: Vec<CollectionView>,
    locations: BTreeMap<String, Location>,
    hidden_items: BTreeSet<String>,
    hidden_types: Vec<crate::vault::Kind>,
    pub view_notice: Option<&'static str>,
}
impl ScopeDirectory {
    pub(crate) fn personal(items: &[crate::vault::Item]) -> Self {
        Self {
            locations: items
                .iter()
                .map(|item| {
                    (
                        item.id.clone(),
                        Location {
                            organization_id: None,
                            collection_ids: Vec::new(),
                        },
                    )
                })
                .collect(),
            ..Self::default()
        }
    }

    pub(crate) fn server(
        organizations: Vec<Organization>,
        collections: Vec<CollectionView>,
        raw: &HashMap<String, Value>,
    ) -> Self {
        let locations = raw
            .iter()
            .filter_map(|(id, raw)| {
                let organization_id = match &raw["organizationId"] {
                    Value::Null => None,
                    Value::String(id) => Some(
                        id.parse::<bitwarden_core::OrganizationId>()
                            .ok()?
                            .to_string(),
                    ),
                    _ => return None,
                };
                let collection_ids = raw["collectionIds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|id| identifier(id).ok())
                    .collect();
                Some((
                    id.clone(),
                    Location {
                        organization_id,
                        collection_ids,
                    },
                ))
            })
            .collect();
        Self {
            organizations: organizations
                .into_iter()
                .filter(Organization::can_access)
                .collect(),
            collections,
            locations,
            ..Self::default()
        }
    }

    /// Presentation only; item actions retain their own current authorization checks.
    pub fn visible(&self, id: &str) -> bool {
        !self.hidden_items.contains(id)
    }

    /// Whether this account offers this kind in navigation and creation.
    pub fn shows_type(&self, kind: crate::vault::Kind) -> bool {
        crate::vault::Kind::OFFERED.contains(&kind) && !self.hidden_types.contains(&kind)
    }

    pub(crate) fn apply_view_policy(
        &mut self,
        directory: &Directory,
        items: &[crate::vault::Item],
        raw: &HashMap<String, Value>,
    ) {
        self.hidden_items.clear();
        self.hidden_types.clear();
        self.view_notice = None;
        let view = directory
            .creation
            .as_ref()
            .and_then(|metadata| metadata.view_policy.as_ref());
        if let Some(view) = view {
            self.hidden_items = items
                .iter()
                .filter(|item| {
                    !item.decryption_failure
                        && raw
                            .get(&item.id)
                            .is_none_or(|raw| !view.permits(item.kind, &raw["organizationId"]))
                })
                .map(|item| item.id.clone())
                .collect();
            self.hidden_types.extend(
                crate::vault::Kind::OFFERED
                    .into_iter()
                    .filter(|kind| !view.shows_type(*kind)),
            );
            if matches!(view, crate::restrictions::ViewPolicy::Unavailable) {
                self.view_notice =
                    Some("Vault visibility rules could not be read. Sync and try again.");
            }
        } else if directory.creation.as_ref().is_none_or(|metadata| {
            metadata
                .restricted_types
                .as_ref()
                .is_none_or(|types| !types.is_empty())
        }) {
            self.view_notice = Some("Sync your vault to refresh item visibility rules.");
        }
    }

    /// The vault dimension only; Trash and Archive are global category filters.
    pub fn matches(&self, scope: &VaultScope, id: &str) -> bool {
        if !self.visible(id) {
            return false;
        }
        if *scope == VaultScope::All {
            return true;
        }
        let Some(location) = self.locations.get(id) else {
            return false;
        };
        match scope {
            VaultScope::All => true,
            VaultScope::Personal => location.organization_id.is_none(),
            VaultScope::Organization(id) => location.organization_id.as_ref() == Some(id),
            VaultScope::Collection {
                organization_id,
                collection_id,
            } => {
                location.organization_id.as_ref() == Some(organization_id)
                    && location.collection_ids.contains(collection_id)
            }
        }
    }

    /// Removed collections return to their organization; removed organizations return to All.
    pub fn reconcile(&self, scope: &VaultScope) -> VaultScope {
        let organization_id = match scope {
            VaultScope::All | VaultScope::Personal => return scope.clone(),
            VaultScope::Organization(id) => id,
            VaultScope::Collection {
                organization_id, ..
            } => organization_id,
        };
        if !self
            .organizations
            .iter()
            .any(|organization| &organization.id == organization_id)
        {
            return VaultScope::All;
        }
        if let VaultScope::Collection { collection_id, .. } = scope
            && !self.collections.iter().any(|collection| {
                &collection.id == collection_id && &collection.organization_id == organization_id
            })
        {
            return VaultScope::Organization(organization_id.clone());
        }
        scope.clone()
    }
}

const MAX_TEXT: usize = 4096;
const MAX_ENCRYPTED: usize = 128 * 1024;
const MAX_DIRECTORY: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
pub(crate) enum Role {
    Owner,
    Admin,
    User,
    Custom,
    Other(u8),
}
impl From<u8> for Role {
    fn from(value: u8) -> Self {
        match value {
            0 => Self::Owner,
            1 => Self::Admin,
            2 => Self::User,
            4 => Self::Custom,
            other => Self::Other(other),
        }
    }
}
impl From<Role> for u8 {
    fn from(value: Role) -> Self {
        match value {
            Role::Owner => 0,
            Role::Admin => 1,
            Role::User => 2,
            Role::Custom => 4,
            Role::Other(value) => value,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "i16", into = "i16")]
pub(crate) enum Status {
    Revoked,
    Invited,
    Accepted,
    Confirmed,
    Staged,
    Other(i16),
}
impl From<i16> for Status {
    fn from(value: i16) -> Self {
        match value {
            -1 => Self::Revoked,
            0 => Self::Invited,
            1 => Self::Accepted,
            2 => Self::Confirmed,
            3 => Self::Staged,
            other => Self::Other(other),
        }
    }
}
impl From<Status> for i16 {
    fn from(value: Status) -> Self {
        match value {
            Status::Revoked => -1,
            Status::Invited => 0,
            Status::Accepted => 1,
            Status::Confirmed => 2,
            Status::Staged => 3,
            Status::Other(value) => value,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
enum CollectionKind {
    Shared,
    DefaultUser,
    Other(u8),
}
impl From<u8> for CollectionKind {
    fn from(value: u8) -> Self {
        match value {
            0 => Self::Shared,
            1 => Self::DefaultUser,
            value => Self::Other(value),
        }
    }
}
impl From<CollectionKind> for u8 {
    fn from(value: CollectionKind) -> Self {
        match value {
            CollectionKind::Shared => 0,
            CollectionKind::DefaultUser => 1,
            CollectionKind::Other(value) => value,
        }
    }
}

/// Organization information used by individual-vault collection controls.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Organization {
    pub id: String,
    pub name: String,
    pub(crate) role: Option<Role>,
    pub(crate) status: Option<Status>,
    pub(crate) enabled: bool,
    pub(crate) is_provider_user: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    is_member: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) use_policies: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    attachment_storage: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    use_events: Option<bool>,
    allow_admin_access_to_all_collection_items: bool,
    edit_any_collection: bool,
    limit_collection_deletion: bool,
}
impl Organization {
    pub(crate) fn creation_context_known(&self) -> bool {
        self.use_policies.is_some()
            && matches!(
                self.role,
                Some(Role::Owner | Role::Admin | Role::User | Role::Custom)
            )
            && matches!(
                self.status,
                Some(
                    Status::Revoked
                        | Status::Invited
                        | Status::Accepted
                        | Status::Confirmed
                        | Status::Staged
                )
            )
    }
    fn can_own_new_cipher(&self) -> bool {
        self.is_member == Some(true) && self.enabled && self.status == Some(Status::Confirmed)
    }
    pub fn is_owner(&self) -> bool {
        self.role == Some(Role::Owner) || self.is_provider_user
    }
    pub fn is_admin(&self) -> bool {
        self.role == Some(Role::Admin) || self.is_owner()
    }
    pub fn can_access(&self) -> bool {
        self.is_owner() || (self.enabled && self.status == Some(Status::Confirmed))
    }
    pub fn can_edit_all_ciphers(&self) -> bool {
        (self.role == Some(Role::Custom) && self.edit_any_collection)
            || (self.allow_admin_access_to_all_collection_items
                && matches!(self.role, Some(Role::Owner | Role::Admin)))
    }
    fn from_wire(value: &Value, provider: bool) -> Result<Self> {
        Ok(Self {
            id: identifier(property(value, "Id"))?,
            name: text(property(value, "Name"), MAX_TEXT)?.unwrap_or_default(),
            use_events: Some(flag(property(value, "UseEvents"))?),
            role: optional(property(value, "Type"))?,
            status: optional(property(value, "Status"))?,
            enabled: flag(property(value, "Enabled"))?,
            is_member: Some(!provider),
            use_policies: optional(property(value, "UsePolicies"))?,
            attachment_storage: Some(match property(value, "MaxStorageGb") {
                Value::Null => false,
                Value::Number(value) => {
                    value
                        .as_f64()
                        .filter(|value| value.is_finite() && *value >= 0.)
                        .context("Invalid organization attachment storage")?
                        > 0.
                }
                _ => anyhow::bail!("Invalid organization attachment storage"),
            }),
            is_provider_user: provider,
            allow_admin_access_to_all_collection_items: flag(property(
                value,
                "AllowAdminAccessToAllCollectionItems",
            ))?,
            edit_any_collection: flag(property(
                property(value, "Permissions"),
                "EditAnyCollection",
            ))?,
            limit_collection_deletion: flag(property(value, "LimitCollectionDeletion"))?,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Collection {
    id: String,
    organization_id: String,
    encrypted_name: Option<String>,
    default_user_collection_email: Option<String>,
    external_id: Option<String>,
    read_only: bool,
    hide_passwords: bool,
    manage: bool,
    kind: CollectionKind,
    has_enabled_access_rule: bool,
}

/// Decrypted collection information; a failed name remains a visible error row.
#[derive(Clone)]
pub struct CollectionView {
    pub id: String,
    pub organization_id: String,
    pub name: String,
    pub external_id: Option<String>,
    pub decryption_failure: bool,
    pub read_only: bool,
    pub hide_passwords: bool,
    pub manage: bool,
    pub assigned: bool,
    pub has_enabled_access_rule: bool,
    kind: CollectionKind,
    default_user_collection_email: Option<String>,
}
impl CollectionView {
    fn check_organization(&self, organization: Option<&Organization>) -> Result<()> {
        ensure!(
            organization.is_none_or(|org| org.id == self.organization_id),
            "Collection organization does not match the supplied organization"
        );
        Ok(())
    }
    pub fn is_default_collection(&self) -> bool {
        self.kind == CollectionKind::DefaultUser
    }
    pub fn can_edit_items(&self, organization: Option<&Organization>) -> Result<bool> {
        self.check_organization(organization)?;
        Ok(matches!(
            self.kind,
            CollectionKind::Shared | CollectionKind::DefaultUser
        ) && (organization.is_some_and(Organization::can_edit_all_ciphers)
            || self.manage
            || (self.assigned && !self.read_only)))
    }
    pub fn can_edit(&self, organization: Option<&Organization>) -> Result<bool> {
        if self.is_default_collection() {
            return Ok(false);
        }
        self.check_organization(organization)?;
        Ok(self.kind == CollectionKind::Shared && self.manage)
    }
    pub fn can_edit_name(&self, organization: Option<&Organization>) -> Result<bool> {
        Ok(self.can_edit(organization)?
            && self
                .default_user_collection_email
                .as_deref()
                .is_none_or(str::is_empty))
    }
    pub fn can_delete(&self, organization: Option<&Organization>) -> Result<bool> {
        self.check_organization(organization)?;
        Ok(self.kind == CollectionKind::Shared
            && self.manage
            && organization.is_none_or(|org| !org.limit_collection_deletion || org.is_admin()))
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Directory {
    subject: String,
    organizations: BTreeMap<String, Organization>,
    collections: BTreeMap<String, Collection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    creation: Option<crate::creation::Metadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    send_policy: Option<crate::send_policy::State>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generator_policy: Option<crate::generator::PolicyState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timeout_policy: Option<crate::session_timeout::Policy>,
}

fn identifier(value: &Value) -> Result<String> {
    Ok(value
        .as_str()
        .context("Missing directory UUID")?
        .parse::<bitwarden_core::OrganizationId>()
        .context("Invalid directory UUID")?
        .to_string())
}
fn optional<T: DeserializeOwned>(value: &Value) -> Result<Option<T>> {
    if value.is_null() {
        Ok(None)
    } else {
        Ok(Some(
            serde_json::from_value(value.clone())
                .context("Invalid organization directory metadata")?,
        ))
    }
}
fn flag(value: &Value) -> Result<bool> {
    match value {
        Value::Null => Ok(false),
        Value::Bool(value) => Ok(*value),
        _ => anyhow::bail!("Invalid organization permission flag"),
    }
}
fn text(value: &Value, max: usize) -> Result<Option<String>> {
    match value {
        Value::Null => Ok(None),
        Value::String(value) if value.len() <= max => Ok(Some(value.clone())),
        _ => anyhow::bail!("Invalid or oversized organization text metadata"),
    }
}
fn list(value: &Value) -> Result<&[Value]> {
    match value {
        Value::Null => Ok(&[]),
        Value::Array(values) => Ok(values),
        _ => anyhow::bail!("Invalid organization directory list"),
    }
}

impl Directory {
    pub(crate) fn uses_send_metadata(&self) -> bool {
        self.send_policy.is_some()
    }
    pub(crate) fn send_policy_options(&self) -> Result<crate::send_policy::Options> {
        self.send_policy
            .as_ref()
            .context("Sync to load Send policy permissions")?
            .options()
    }
    pub(crate) fn timeout_policy(&self) -> Option<&crate::session_timeout::Policy> {
        self.timeout_policy.as_ref()
    }
    /// A departed organization's requirements remain until the next sync.
    pub(crate) fn generator_policy(&self) -> Result<crate::generator::Policy> {
        self.generator_policy
            .as_ref()
            .map_or_else(|| Ok(Default::default()), |state| state.policy())
    }
    pub(crate) fn uses_event_metadata(&self) -> bool {
        self.organizations
            .values()
            .any(|org| org.use_events.is_some())
    }
    pub(crate) fn ownership_events_enabled(&self, id: &str) -> Result<bool> {
        let Some(org) = self
            .organizations
            .get(id)
            .filter(|org| org.status == Some(Status::Confirmed) || org.is_provider_user)
        else {
            return Ok(false);
        };
        org.use_events
            .context("Sync to check organization event permissions")
    }
    pub(crate) fn forget_organization(&mut self, id: &str) {
        let invalidate_policy = self
            .organizations
            .get(id)
            .is_some_and(Organization::can_access);
        self.organizations.remove(id);
        self.send_policy = None;
        if self
            .timeout_policy
            .as_ref()
            .is_some_and(|policy| policy.organization == id)
        {
            self.timeout_policy = None;
        }
        self.collections
            .retain(|_, collection| collection.organization_id != id);
        if invalidate_policy {
            self.creation = None;
        } else if let Some(metadata) = self.creation.as_mut() {
            metadata
                .collection_order
                .retain(|id| self.collections.contains_key(id));
        }
    }
    pub(crate) fn uses_migration_metadata(&self) -> bool {
        self.creation
            .as_ref()
            .is_some_and(|metadata| metadata.migration_policy.is_some())
    }

    pub(crate) fn migration_organization(&self) -> Result<Option<&Organization>> {
        let state = self
            .creation
            .as_ref()
            .and_then(|metadata| metadata.migration_policy.as_ref());
        match state {
            Some(crate::creation::MigrationPolicy::Ready { candidate }) => {
                let organization = candidate
                    .as_ref()
                    .and_then(|candidate| self.organizations.get(&candidate.organization_id))
                    .filter(|org| org.status == Some(Status::Confirmed));
                if let Some(org) = organization {
                    self.ownership_events_enabled(&org.id)?;
                }
                Ok(organization)
            }
            _ => anyhow::bail!("Sync your vault to check organization transfer requirements"),
        }
    }

    pub(crate) fn uses_attachment_storage_metadata(&self) -> bool {
        self.organizations
            .values()
            .any(|org| org.attachment_storage.is_some())
    }

    pub(crate) fn require_attachment_storage(&self, id: &str) -> Result<()> {
        ensure!(
            self.attachment_storage_entitled(id)?,
            "This organization needs file storage before uploading attachments"
        );
        Ok(())
    }

    pub(crate) fn attachment_storage_entitled(&self, id: &str) -> Result<bool> {
        let Some(org) = self
            .organizations
            .get(id)
            .filter(|org| org.status == Some(Status::Confirmed) || org.is_provider_user)
        else {
            return Ok(true);
        };
        match org.attachment_storage {
            Some(value) => Ok(value),
            None => anyhow::bail!(
                "Sync to check this organization's attachment storage before uploading"
            ),
        }
    }

    pub(crate) fn uses_view_metadata(&self) -> bool {
        self.creation
            .as_ref()
            .is_some_and(|metadata| metadata.view_policy.is_some())
    }
    pub(crate) fn has_creation_owner(&self) -> bool {
        if !self.uses_restricted_metadata() {
            return false;
        }
        matches!(
            self.creation.as_ref().map(|metadata| &metadata.policy),
            Some(crate::creation::PolicyState::Ready { personal_allowed })
                if *personal_allowed || self.organizations.values().any(Organization::can_own_new_cipher)
        )
    }

    pub(crate) fn uses_restricted_metadata(&self) -> bool {
        self.creation
            .as_ref()
            .is_some_and(|metadata| metadata.restricted_types.is_some())
    }

    pub(crate) fn creation_kind_allowed(&self, kind: crate::vault::Kind) -> bool {
        self.creation
            .as_ref()
            .and_then(|metadata| metadata.restricted_types.as_ref())
            .is_some_and(|types| !types.contains(&crate::creation::cipher_type(kind)))
    }

    pub(crate) fn permits_clone(&self, cipher: &Value) -> bool {
        let Some(owner) = cipher["organizationId"].as_str() else {
            return cipher["organizationId"].is_null();
        };
        self.organizations
            .get(owner)
            .is_some_and(Organization::can_access)
            && cipher["collectionIds"].as_array().is_some_and(|ids| {
                ids.iter().filter_map(Value::as_str).any(|id| {
                    self.collections.get(id).is_some_and(|collection| {
                        collection.organization_id == owner && collection.manage
                    })
                })
            })
    }

    pub(crate) fn clone_excludes_default(&self, cipher: &Value) -> bool {
        cipher["collectionIds"].as_array().is_some_and(|ids| {
            !ids.is_empty()
                && ids.iter().all(|id| {
                    id.as_str()
                        .and_then(|id| self.collections.get(id))
                        .is_some_and(|collection| collection.kind == CollectionKind::Shared)
                })
        })
    }

    pub(crate) fn clone_destination_allowed(
        &self,
        cipher: &Value,
        destination: &crate::creation::Destination,
    ) -> bool {
        if !self.clone_excludes_default(cipher) {
            return true;
        }
        match destination {
            crate::creation::Destination::Personal => true,
            crate::creation::Destination::Organization { collection_ids, .. } => {
                collection_ids.iter().all(|id| {
                    self.collections
                        .get(id)
                        .is_some_and(|collection| collection.kind == CollectionKind::Shared)
                })
            }
        }
    }

    pub(crate) fn uses_creation_metadata(&self) -> bool {
        self.creation.is_some()
            || self
                .organizations
                .values()
                .any(|org| org.is_member.is_some() || org.use_policies.is_some())
    }

    pub(crate) fn creation_options(&self, keys: &KeyContext) -> crate::creation::Options {
        use crate::creation::{CollectionChoice, Options, OrganizationChoice, PolicyState};
        let Some(metadata) = &self.creation else {
            return Options {
                notice: Some("Sync your vault to load creation permissions."),
                ..Options::default()
            };
        };
        let personal_allowed = match metadata.policy {
            PolicyState::Ready { personal_allowed } => personal_allowed,
            PolicyState::Unknown => {
                return Options {
                    notice: Some("Sync your vault to load creation permissions."),
                    ..Options::default()
                };
            }
            PolicyState::Unavailable => {
                return Options {
                    notice: Some("Creation permissions could not be read. Sync and try again."),
                    ..Options::default()
                };
            }
        };
        let Some(restricted_types) = &metadata.restricted_types else {
            return Options {
                notice: Some("Sync your vault to load creation permissions."),
                ..Options::default()
            };
        };
        let names: BTreeMap<_, _> = self
            .collections(keys)
            .into_iter()
            .map(|view| (view.id.clone(), view))
            .collect();
        let organizations = self
            .organizations
            .values()
            .filter(|org| org.can_own_new_cipher())
            .map(|org| {
                let mut collections = metadata
                    .collection_order
                    .iter()
                    .filter_map(|id| self.collections.get(id))
                    .filter(|collection| {
                        collection.organization_id == org.id
                            && !collection.read_only
                            && matches!(
                                collection.kind,
                                CollectionKind::Shared | CollectionKind::DefaultUser
                            )
                    })
                    .filter_map(|collection| names.get(&collection.id))
                    .map(|view| CollectionChoice {
                        id: view.id.clone(),
                        name: if view.is_default_collection()
                            && view.default_user_collection_email.is_none()
                        {
                            "My items".into()
                        } else {
                            view.name.clone()
                        },
                        is_default: view.is_default_collection(),
                    })
                    .collect::<Vec<_>>();
                collections.sort_by_key(|collection| !collection.is_default);
                OrganizationChoice {
                    id: org.id.clone(),
                    name: org.name.clone(),
                    collections,
                }
            })
            .collect();
        Options {
            ready: true,
            personal_allowed,
            organizations,
            notice: None,
            restricted_types: restricted_types.clone(),
        }
    }

    pub(crate) fn validate_creation(
        &self,
        destination: &crate::creation::Destination,
    ) -> Result<crate::creation::Destination> {
        use crate::creation::{Destination, PolicyState};
        ensure!(
            self.uses_restricted_metadata(),
            "Sync your vault to load creation permissions"
        );
        let policy = self.creation.as_ref().map(|metadata| &metadata.policy);
        let Some(PolicyState::Ready { personal_allowed }) = policy else {
            anyhow::bail!("Sync your vault to load creation permissions");
        };
        match destination {
            Destination::Personal => {
                ensure!(
                    *personal_allowed,
                    "Your organization requires an organization owner"
                );
                Ok(Destination::Personal)
            }
            Destination::Organization {
                organization_id,
                collection_ids,
            } => {
                let organization_id = identifier(&Value::String(organization_id.clone()))?;
                let org = self
                    .organizations
                    .get(&organization_id)
                    .context("The selected organization is no longer available")?;
                ensure!(
                    org.can_own_new_cipher(),
                    "The selected organization cannot own new items for this account"
                );
                ensure!(
                    !collection_ids.is_empty(),
                    "Select at least one editable collection"
                );
                let mut seen = BTreeSet::new();
                let mut selected = Vec::with_capacity(collection_ids.len());
                for id in collection_ids {
                    let id = identifier(&Value::String(id.clone()))?;
                    ensure!(seen.insert(id.clone()), "Select each collection only once");
                    let collection = self
                        .collections
                        .get(&id)
                        .context("The selected collection is no longer available")?;
                    ensure!(
                        collection.organization_id == organization_id
                            && !collection.read_only
                            && matches!(
                                collection.kind,
                                CollectionKind::Shared | CollectionKind::DefaultUser
                            ),
                        "The selected collection cannot receive new items"
                    );
                    selected.push(id);
                }
                Ok(Destination::Organization {
                    organization_id,
                    collection_ids: selected,
                })
            }
        }
    }

    pub(crate) fn assignment_options(
        &self,
        keys: &KeyContext,
        ciphers: &[&Value],
        origin: &crate::assignment::Origin,
    ) -> Result<crate::assignment::Options> {
        use crate::{
            assignment::{Options, Origin},
            creation::{CollectionChoice, OrganizationChoice},
        };
        let owners = ciphers
            .iter()
            .filter_map(|cipher| cipher["organizationId"].as_str())
            .collect::<BTreeSet<_>>();
        ensure!(
            owners.len() <= 1,
            "Select items from at most one organization"
        );
        let owner = owners.first().map(|owner| (*owner).to_owned());
        let can_default = ciphers.iter().all(|cipher| {
            cipher["collectionIds"].as_array().is_none_or(|ids| {
                ids.is_empty()
                    || ids.iter().any(|id| {
                        id.as_str()
                            .and_then(|id| self.collections.get(id))
                            .is_some_and(|collection| {
                                collection.kind == CollectionKind::DefaultUser
                            })
                    })
            })
        });
        let views = self.collections(keys);
        let active_id = origin.active_collection()?;
        let active = active_id.as_deref();
        let mut locked_collections = Vec::new();
        let organizations = self
            .organizations
            .values()
            .filter(|org| {
                org.enabled && org.status == Some(Status::Confirmed) && keys.contains(&org.id)
            })
            .filter(|org| owner.as_ref().is_none_or(|owner| owner == &org.id))
            .map(|org| {
                let mut collections = Vec::new();
                for view in views
                    .iter()
                    .filter(|view| view.organization_id == org.id)
                    .filter(|view| can_default || !view.is_default_collection())
                    .filter(|view| {
                        matches!(
                            view.kind,
                            CollectionKind::Shared | CollectionKind::DefaultUser
                        )
                    })
                {
                    let allowed = if owner.is_some() {
                        (!matches!(origin, Origin::Item) || !view.read_only)
                            && view.can_edit_items(Some(org))?
                    } else {
                        !view.read_only
                    };
                    let keep_active = owner.is_some()
                        && Some(view.id.as_str()) == active
                        && view.read_only
                        && !view.can_edit_items(Some(org))?
                        && ciphers.iter().all(|cipher| {
                            cipher["collectionIds"]
                                .as_array()
                                .is_some_and(|ids| ids.contains(&Value::String(view.id.clone())))
                        });
                    if keep_active {
                        locked_collections.push(view.id.clone());
                    }
                    if allowed || keep_active {
                        collections.push(CollectionChoice {
                            id: view.id.clone(),
                            name: view.name.clone(),
                            is_default: view.is_default_collection(),
                        });
                    }
                }
                Ok(OrganizationChoice {
                    id: org.id.clone(),
                    name: org.name.clone(),
                    collections,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let selected = if ciphers.len() == 1 && owner.is_some() {
            organizations
                .first()
                .into_iter()
                .flat_map(|org| org.collections.iter())
                .filter(|collection| {
                    ciphers[0]["collectionIds"]
                        .as_array()
                        .is_some_and(|ids| ids.contains(&Value::String(collection.id.clone())))
                })
                .filter(|collection| Some(collection.id.as_str()) != active)
                .map(|collection| collection.id.clone())
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let mut selected = selected;
        if let Some(active) = active.filter(|active| {
            organizations.iter().any(|org| {
                org.collections
                    .iter()
                    .any(|collection| collection.id == *active)
            })
        }) {
            selected.push(active.into());
        }
        Ok(Options {
            locked_collections,
            organizations,
            owner,
            selected,
            personal_count: ciphers
                .iter()
                .filter(|cipher| cipher["organizationId"].is_null())
                .count(),
        })
    }

    pub(crate) fn assignment_can_edit_all(&self, id: &str) -> bool {
        self.organizations
            .get(id)
            .is_some_and(Organization::can_edit_all_ciphers)
    }
    pub(crate) fn changed_organizations(
        previous: Option<&Self>,
        current: Option<&Self>,
    ) -> BTreeSet<String> {
        let mut changed = BTreeSet::new();
        for directory in [previous, current].into_iter().flatten() {
            for id in directory.organizations.keys() {
                if previous.and_then(|directory| directory.organizations.get(id))
                    != current.and_then(|directory| directory.organizations.get(id))
                {
                    changed.insert(id.clone());
                }
            }
            for (id, collection) in &directory.collections {
                if previous.and_then(|directory| directory.collections.get(id))
                    != current.and_then(|directory| directory.collections.get(id))
                {
                    changed.insert(collection.organization_id.clone());
                }
            }
        }
        changed
    }
    pub(crate) fn from_sync(value: &Value) -> Result<Option<Self>> {
        let profile = property(value, "Profile");
        let old = property(profile, "Organizations");
        let new = property(profile, "OrganizationsNew");
        let direct = list(if new.is_null() { old } else { new })?;
        let providers = list(property(profile, "ProviderOrganizations"))?;
        let collections = list(property(value, "Collections"))?;
        let subject = property(profile, "Id");
        if subject.is_null() {
            ensure!(
                direct.is_empty() && providers.is_empty() && collections.is_empty(),
                "Organization directory is missing its account identity"
            );
            return Ok(None);
        }
        let subject = identifier(subject)?;
        let mut directory = Self {
            subject,
            organizations: BTreeMap::new(),
            collections: BTreeMap::new(),
            creation: None,
            send_policy: None,
            generator_policy: None,
            timeout_policy: None,
        };
        for value in direct {
            let organization = Organization::from_wire(value, false)?;
            directory
                .organizations
                .insert(organization.id.clone(), organization);
        }
        for value in providers {
            let organization = Organization::from_wire(value, true)?;
            directory
                .organizations
                .entry(organization.id.clone())
                .and_modify(|org| org.is_provider_user = true)
                .or_insert(organization);
        }
        for value in collections {
            let collection = Collection {
                id: identifier(property(value, "Id"))?,
                organization_id: identifier(property(value, "OrganizationId"))?,
                encrypted_name: text(property(value, "Name"), MAX_ENCRYPTED)?,
                default_user_collection_email: text(
                    property(value, "DefaultUserCollectionEmail"),
                    MAX_TEXT,
                )?,
                external_id: text(property(value, "ExternalId"), MAX_TEXT)?,
                read_only: flag(property(value, "ReadOnly"))?,
                hide_passwords: flag(property(value, "HidePasswords"))?,
                manage: flag(property(value, "Manage"))?,
                kind: optional(property(value, "Type"))?.unwrap_or(CollectionKind::Shared),
                has_enabled_access_rule: flag(property(value, "HasEnabledAccessRule"))?,
            };
            directory
                .collections
                .insert(collection.id.clone(), collection);
        }
        let mut policy = crate::creation::PolicyState::from_sync(value, &directory.organizations);
        let view = crate::restrictions::ViewPolicy::from_sync(value, &directory.organizations);
        let restricted_types = view
            .as_ref()
            .and_then(crate::restrictions::ViewPolicy::types);
        if matches!(policy, crate::creation::PolicyState::Ready { .. })
            && restricted_types.is_none()
        {
            policy = crate::creation::PolicyState::Unavailable;
        }
        let view_policy = if matches!(policy, crate::creation::PolicyState::Ready { .. }) {
            view.unwrap_or(crate::restrictions::ViewPolicy::Unavailable)
        } else {
            crate::restrictions::ViewPolicy::Unavailable
        };
        directory.creation = Some(crate::creation::Metadata {
            migration_policy: Some(
                if matches!(policy, crate::creation::PolicyState::Ready { .. }) {
                    crate::creation::MigrationPolicy::from_sync(value, &directory.organizations)
                } else {
                    crate::creation::MigrationPolicy::Unavailable
                },
            ),
            policy,
            view_policy: Some(view_policy),
            restricted_types,
            collection_order: collections
                .iter()
                .map(|value| identifier(property(value, "Id")))
                .collect::<Result<_>>()?,
        });
        directory.send_policy = Some(crate::send_policy::State::from_sync(
            value,
            &directory.organizations,
        ));
        directory.timeout_policy =
            crate::session_timeout::Policy::from_sync(value, &directory.organizations);
        directory.generator_policy =
            crate::generator::PolicyState::from_sync(value, &directory.organizations);
        directory.validate(None)?;
        Ok(Some(directory))
    }
    pub(crate) fn validate(&self, subject: Option<&str>) -> Result<()> {
        if let Some(policy) = &self.send_policy {
            policy.validate()?;
        }
        if let Some(metadata) = &self.creation {
            if let Some(crate::creation::MigrationPolicy::Ready { candidate }) =
                &metadata.migration_policy
            {
                ensure!(
                    matches!(metadata.policy, crate::creation::PolicyState::Ready { .. }),
                    "Cached migration policy has incomplete organization context"
                );
                if let Some(candidate) = candidate {
                    ensure!(
                        identifier(&Value::String(candidate.organization_id.clone()))?
                            == candidate.organization_id,
                        "Invalid cached migration organization"
                    );
                    ensure!(
                        chrono::DateTime::from_timestamp_millis(candidate.revision_millis)
                            .is_some(),
                        "Invalid cached migration revision"
                    );
                }
            }
            if let Some(crate::restrictions::ViewPolicy::Ready { allow_view }) =
                &metadata.view_policy
            {
                ensure!(
                    matches!(metadata.policy, crate::creation::PolicyState::Ready { .. })
                        && metadata.restricted_types.as_ref()
                            == Some(&allow_view.keys().copied().collect::<Vec<_>>()),
                    "Inconsistent cached item visibility rules"
                );
                for owners in allow_view.values() {
                    ensure!(
                        owners.windows(2).all(|pair| pair[0] < pair[1])
                            && owners.iter().all(|id| self
                                .organizations
                                .get(id)
                                .is_some_and(|org| org.status == Some(Status::Confirmed)
                                    || org.is_provider_user)),
                        "Invalid cached item visibility organization"
                    );
                }
            }
            if let Some(types) = &metadata.restricted_types {
                ensure!(
                    types.windows(2).all(|pair| pair[0] < pair[1])
                        && types
                            .iter()
                            .all(|kind| (1..=u64::from(u8::MAX)).contains(kind)),
                    "Invalid cached restricted item types"
                );
            }
            let order: BTreeSet<_> = metadata.collection_order.iter().collect();
            ensure!(
                order.len() == metadata.collection_order.len()
                    && order == self.collections.keys().collect(),
                "Invalid cached creation collection order"
            );
            if matches!(metadata.policy, crate::creation::PolicyState::Ready { .. }) {
                ensure!(
                    self.organizations
                        .values()
                        .all(Organization::creation_context_known),
                    "Cached creation policy has incomplete organization context"
                );
            }
        }
        ensure!(
            serde_json::to_vec(self)?.len() <= MAX_DIRECTORY,
            "Organization directory exceeds its size limit"
        );
        let _: bitwarden_core::UserId = self
            .subject
            .parse()
            .context("Invalid directory account UUID")?;
        if let Some(subject) = subject {
            let subject = subject
                .parse::<bitwarden_core::UserId>()
                .context("Invalid expected directory account UUID")?;
            ensure!(
                subject.to_string() == self.subject,
                "Organization directory account changed"
            );
        }
        for (id, org) in &self.organizations {
            ensure!(
                id == &org.id
                    && identifier(&Value::String(id.clone()))? == *id
                    && org.name.len() <= MAX_TEXT,
                "Invalid cached organization metadata"
            );
        }
        for (id, collection) in &self.collections {
            ensure!(
                id == &collection.id
                    && identifier(&Value::String(id.clone()))? == *id
                    && identifier(&Value::String(collection.organization_id.clone()))?
                        == collection.organization_id
                    && collection
                        .encrypted_name
                        .as_ref()
                        .is_none_or(|name| name.len() <= MAX_ENCRYPTED)
                    && collection
                        .default_user_collection_email
                        .as_ref()
                        .is_none_or(|email| email.len() <= MAX_TEXT)
                    && collection
                        .external_id
                        .as_ref()
                        .is_none_or(|id| id.len() <= MAX_TEXT),
                "Invalid cached collection metadata"
            );
        }
        Ok(())
    }
    pub(crate) fn organizations(&self) -> Vec<Organization> {
        self.organizations.values().cloned().collect()
    }
    pub(crate) fn collections(&self, keys: &KeyContext) -> Vec<CollectionView> {
        self.collections
            .values()
            .map(|collection| {
                let result = (|| {
                    let key = keys.item_key(&collection.organization_id, None)?;
                    let name = collection
                        .encrypted_name
                        .as_deref()
                        .context("Missing collection name")?;
                    let plain = crate::server::decrypt(name, &key)?;
                    Ok::<_, anyhow::Error>(std::str::from_utf8(&plain)?.to_owned())
                })();
                let (name, decryption_failure) = match result {
                    Ok(name) => (name, false),
                    Err(_) => ("[error: cannot decrypt]".into(), true),
                };
                CollectionView {
                    id: collection.id.clone(),
                    organization_id: collection.organization_id.clone(),
                    name: collection
                        .default_user_collection_email
                        .clone()
                        .unwrap_or(name),
                    external_id: collection.external_id.clone(),
                    decryption_failure,
                    read_only: collection.read_only,
                    hide_passwords: collection.hide_passwords,
                    manage: collection.manage,
                    assigned: true,
                    has_enabled_access_rule: collection.has_enabled_access_rule,
                    kind: collection.kind,
                    default_user_collection_email: collection.default_user_collection_email.clone(),
                }
            })
            .collect()
    }
}
