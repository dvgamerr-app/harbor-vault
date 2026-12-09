//! Personal export decisions from authenticated sync metadata, never UI guesses.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum ExportPolicy {
    #[default]
    Unknown,
    Invalid {
        reason: String,
    },
    Known {
        disabled: bool,
        ownership: bool,
        restricted: Vec<u64>,
        inventory_complete: bool,
        folder_order: Vec<String>,
    },
}

struct ContextRow {
    id: String,
    status: i64,
    role: u64,
    enabled: bool,
    use_policies: bool,
    provider: bool,
}

fn id(value: &Value) -> Result<String> {
    let text = value
        .as_str()
        .context("Missing organization or policy ID")?;
    ensure!(
        text.len() == 36
            && text
                .bytes()
                .enumerate()
                .all(|(index, byte)| if [8, 13, 18, 23].contains(&index) {
                    byte == b'-'
                } else {
                    byte.is_ascii_hexdigit()
                }),
        "Invalid organization or policy ID"
    );
    Ok(text.to_ascii_lowercase())
}
fn flag(value: &Value) -> Result<bool> {
    value
        .as_bool()
        .context("Missing or invalid organization/policy boolean")
}
fn array(value: &Value) -> Result<&Vec<Value>> {
    value
        .as_array()
        .context("Invalid organization/policy array")
}

fn contexts(profile: &Value) -> Result<Vec<ContextRow>> {
    let empty = Value::Array(Vec::new());
    let members = if !profile["organizationsNew"].is_null() {
        &profile["organizationsNew"]
    } else if !profile["organizations"].is_null() {
        &profile["organizations"]
    } else {
        &empty
    };
    let providers = if profile["providerOrganizations"].is_null() {
        &empty
    } else {
        &profile["providerOrganizations"]
    };
    let mut rows: Vec<ContextRow> = Vec::new();
    for (source, provider) in [(array(members)?, false), (array(providers)?, true)] {
        for raw in source {
            let key = id(&raw["id"])?;
            if let Some(index) = rows.iter().position(|row| row.id == key) {
                if provider {
                    rows[index].provider = true;
                    continue;
                }
                rows.remove(index);
            }
            let status = raw["status"]
                .as_i64()
                .context("Missing organization membership status")?;
            let role = raw["type"]
                .as_u64()
                .context("Missing organization membership role")?;
            ensure!(
                (-1..=3).contains(&status) && [0, 1, 2, 4].contains(&role),
                "Unsupported organization membership status/role"
            );
            rows.push(ContextRow {
                id: key,
                status,
                role,
                enabled: flag(&raw["enabled"])?,
                use_policies: flag(&raw["usePolicies"])?,
                provider,
            });
        }
    }
    // The source combines confirmed/provider contexts with accepted contexts before SDK filtering.
    rows.retain(|row| matches!(row.status, 1 | 2) || row.provider);
    Ok(rows)
}

impl ExportPolicy {
    pub(crate) fn is_unknown(&self) -> bool {
        matches!(self, Self::Unknown)
    }

    pub(crate) fn from_sync(sync: &Value) -> Self {
        match Self::evaluate(sync) {
            Ok(policy) => policy,
            Err(error) => Self::Invalid {
                reason: format!("Cannot verify export policies: {error:#}"),
            },
        }
    }

    fn evaluate(sync: &Value) -> Result<Self> {
        ensure!(
            sync["profile"].is_object(),
            "Missing account policy profile"
        );
        let contexts = contexts(&sync["profile"])?;
        let current = &sync["policiesNew"];
        let source = if current.is_null() {
            &sync["policies"]
        } else {
            let rows = array(current)?;
            if rows.is_empty() {
                &sync["policies"]
            } else {
                current
            }
        };
        let empty = Value::Array(Vec::new());
        let source = if source.is_null() {
            ensure!(
                current.is_array(),
                "Sync did not include policy information"
            );
            &empty
        } else {
            source
        };
        let mut policies: Vec<(String, &Value)> = Vec::new();
        for raw in array(source)? {
            let key = id(&raw["id"])?;
            if let Some(existing) = policies.iter_mut().find(|row| row.0 == key) {
                existing.1 = raw;
            } else {
                policies.push((key, raw));
            }
        }
        let mut disabled = false;
        let mut ownership = false;
        let mut restricted = Vec::new();
        for (_, raw) in policies {
            let kind = raw["type"].as_u64().context("Missing policy type")?;
            ensure!(kind <= 23, "Unsupported server policy type");
            let organization = id(&raw["organizationId"])?;
            let enabled = flag(&raw["enabled"])?;
            if !enabled || ![5, 10, 15].contains(&kind) {
                continue;
            }
            let applies = contexts
                .iter()
                .find(|row| row.id == organization)
                .is_none_or(|row| {
                    row.enabled
                        && row.use_policies
                        && !row.provider
                        && (kind == 15 || ![0, 1].contains(&row.role))
                        && matches!(row.status, 1 | 2)
                });
            if !applies {
                continue;
            }
            let revision = raw["revisionDate"]
                .as_str()
                .context("Missing enforced policy revision date")?;
            chrono::DateTime::parse_from_rfc3339(revision)
                .map_err(|_| anyhow::anyhow!("Invalid policy revision date"))?;
            match kind {
                5 => ownership = true,
                10 => disabled = true,
                15 => {
                    let default = serde_json::json!([3]);
                    let data = if raw["data"].is_null() {
                        &default
                    } else {
                        &raw["data"]
                    };
                    for value in array(data)? {
                        let kind = value.as_u64().context("Invalid restricted item type")?;
                        ensure!((1..=8).contains(&kind), "Unsupported restricted item type");
                        if !restricted.contains(&kind) {
                            restricted.push(kind);
                        }
                    }
                }
                _ => unreachable!("Only relevant policy types reach this branch"),
            }
        }
        let ciphers = sync["ciphers"]
            .as_array()
            .context("Missing personal item inventory")?;
        let inventory_complete = ciphers.iter().all(|row| {
            !row["organizationId"].is_null()
                || !row["deletedDate"].is_null()
                || Self::gated(row)
                || row["type"]
                    .as_u64()
                    .is_some_and(|kind| (1..=8).contains(&kind))
        });
        let mut folder_order = Vec::new();
        if let Some(folders) = sync["folders"].as_array() {
            for folder in folders {
                let id = folder["id"].as_str().context("Missing export folder ID")?;
                if !folder_order.iter().any(|value| value == id) {
                    folder_order.push(id.to_owned());
                }
            }
        }
        Ok(Self::Known {
            disabled,
            ownership,
            restricted,
            inventory_complete,
            folder_order,
        })
    }

    pub(crate) fn check(&self) -> Result<()> {
        match self {
            Self::Unknown => anyhow::bail!(
                "Sync to verify personal export policies before exporting this account"
            ),
            Self::Invalid { reason } => anyhow::bail!("{reason}"),
            Self::Known { disabled: true, .. } => {
                anyhow::bail!("Personal vault export is disabled by organization policy")
            }
            Self::Known {
                ownership: true, ..
            } => anyhow::bail!(
                "Personal vault export is unavailable under organization data ownership policy"
            ),
            Self::Known { .. } => Ok(()),
        }
    }
    pub(crate) fn inventory_complete(&self) -> bool {
        matches!(
            self,
            Self::Known {
                inventory_complete: true,
                ..
            }
        )
    }
    pub(crate) fn folder_order(&self) -> &[String] {
        match self {
            Self::Known { folder_order, .. } => folder_order,
            _ => &[],
        }
    }
    pub(crate) fn restricted(&self, kind: u64) -> bool {
        matches!(self,Self::Known{restricted,..} if restricted.contains(&kind))
    }
    pub(crate) fn gated(raw: &Value) -> bool {
        raw["isPartial"].as_bool() == Some(true) || !raw["partialData"].is_null()
    }
}
