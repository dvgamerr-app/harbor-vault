//! Custom-field drafts and presentation, retaining encrypted source row identity.
use crate::vault::Kind;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// HTML text/password inputs remove CR and LF from their displayed value.
pub fn single_line(value: &str) -> String {
    value
        .chars()
        .filter(|ch| !matches!(ch, '\r' | '\n'))
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldType {
    Text,
    Hidden,
    Boolean,
    Linked,
    Unsupported,
}
impl FieldType {
    pub fn wire(self) -> Option<i64> {
        match self {
            Self::Text => Some(0),
            Self::Hidden => Some(1),
            Self::Boolean => Some(2),
            Self::Linked => Some(3),
            Self::Unsupported => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Hidden => "Hidden",
            Self::Boolean => "Checkbox",
            Self::Linked => "Linked",
            Self::Unsupported => "Unsupported",
        }
    }
    pub fn from_wire(value: Option<i64>) -> Self {
        match value {
            Some(0) => Self::Text,
            Some(1) => Self::Hidden,
            Some(2) => Self::Boolean,
            Some(3) => Self::Linked,
            _ => Self::Unsupported,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Field {
    pub name: String,
    pub value: Option<String>,
    #[zeroize(skip)]
    pub kind: FieldType,
    #[zeroize(skip)]
    pub linked_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub(crate) source_index: Option<usize>,
}
impl Field {
    pub fn new(kind: FieldType, name: String, item_kind: Kind) -> Result<Self> {
        ensure!(
            kind != FieldType::Unsupported,
            "Unsupported custom field type"
        );
        ensure!(!name.is_empty(), "Field label is required");
        let linked_id = if kind == FieldType::Linked {
            Some(
                linked_options(item_kind)
                    .first()
                    .ok_or_else(|| anyhow::anyhow!("This item type has no linked fields"))?
                    .0,
            )
        } else {
            None
        };
        Ok(Self {
            name,
            kind,
            value: (kind == FieldType::Boolean).then(|| "false".into()),
            linked_id,
            source_index: None,
        })
    }
    pub fn editable(&self, sensitive: bool) -> bool {
        self.kind != FieldType::Unsupported
            && (self.kind != FieldType::Hidden || sensitive || self.source_index.is_none())
    }
    pub fn checked(&self) -> bool {
        self.value.as_deref() == Some("true")
    }
    pub fn can_copy(&self) -> bool {
        matches!(self.kind, FieldType::Text | FieldType::Hidden)
            && self.value.as_ref().is_some_and(|value| !value.is_empty())
    }
    pub fn linked_label(&self, kind: Kind) -> &'static str {
        linked_label(kind, self.linked_id).unwrap_or_default()
    }
}

pub fn validate(fields: &[Field]) -> Result<()> {
    let bytes: usize = fields
        .iter()
        .map(|field| field.name.len() + field.value.as_ref().map_or(0, String::len))
        .sum();
    ensure!(bytes <= 65536, "Custom fields are too large");
    for field in fields {
        ensure!(field.name.len() <= 1024, "Custom field label is too large");
        if field.source_index.is_none() {
            ensure!(
                !field.name.is_empty() && field.kind != FieldType::Unsupported,
                "Field label and supported type are required"
            );
        }
    }
    Ok(())
}

/// Source decorator sort order, which differs from numeric linked IDs.
pub fn linked_options(kind: Kind) -> Vec<(i64, &'static str)> {
    let ids: &[i64] = match kind {
        Kind::Login => &[100, 101],
        Kind::Card => &[300, 305, 304, 301, 302, 303],
        Kind::Identity => &[
            400, 416, 401, 418, 417, 413, 409, 412, 414, 415, 410, 411, 402, 403, 404, 405, 406,
            407, 408,
        ],
        _ => &[],
    };
    ids.iter()
        .map(|&id| {
            (
                id,
                linked_label(kind, Some(id)).expect("Known source linked ID"),
            )
        })
        .collect()
}

/// The source detail view shows the linked property's label, never its current value.
pub fn linked_label(kind: Kind, id: Option<i64>) -> Option<&'static str> {
    Some(match (kind, id?) {
        (Kind::Login, 100) => "Username",
        (Kind::Login, 101) => "Password",
        (Kind::Card, 300) => "Cardholder name",
        (Kind::Card, 301) => "Expiration month",
        (Kind::Card, 302) => "Expiration year",
        (Kind::Card, 303) => "Security code",
        (Kind::Card, 304) => "Brand",
        (Kind::Card, 305) => "Number",
        (Kind::Identity, 400) => "Title",
        (Kind::Identity, 401) => "Middle name",
        (Kind::Identity, 402) => "Address 1",
        (Kind::Identity, 403) => "Address 2",
        (Kind::Identity, 404) => "Address 3",
        (Kind::Identity, 405) => "City / Town",
        (Kind::Identity, 406) => "State / Province",
        (Kind::Identity, 407) => "ZIP / Postal code",
        (Kind::Identity, 408) => "Country",
        (Kind::Identity, 409) => "Company",
        (Kind::Identity, 410) => "Email",
        (Kind::Identity, 411) => "Phone",
        (Kind::Identity, 412) => "Social Security number",
        (Kind::Identity, 413) => "Username",
        (Kind::Identity, 414) => "Passport number",
        (Kind::Identity, 415) => "License number",
        (Kind::Identity, 416) => "First name",
        (Kind::Identity, 417) => "Last name",
        (Kind::Identity, 418) => "Full name",
        _ => return None,
    })
}
