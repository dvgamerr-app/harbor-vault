use super::{Document, Field, Value};
use crate::{
    custom_fields::FieldType,
    vault::{Item, Kind},
};
use anyhow::Result;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// Only metadata permitted by the current backend verification state.
#[derive(Default, Zeroize, ZeroizeOnDrop)]
pub(crate) struct Metadata {
    pub field_strings: Vec<String>,
    pub attachment_names: Vec<String>,
    pub organization_id: String,
    pub subtitle: Option<String>,
}

impl Document {
    pub fn local(item: &Item) -> Result<Self> {
        Self::project(item, Metadata::local(item), true, true)
    }

    pub(crate) fn project(
        item: &Item,
        mut metadata: Metadata,
        readable: bool,
        sensitive: bool,
    ) -> Result<Self> {
        let mut document = Self {
            fields: std::array::from_fn(|i| match Field::ALL[i] {
                Field::LoginUris | Field::Fields | Field::Attachments => Value::Array(Vec::new()),
                _ => Value::Text(String::new()),
            }),
        };
        let mut set = |field: Field, value| document.fields[field as usize] = value;
        set(
            Field::ShortId,
            Value::Text(item.id.chars().take(8).collect()),
        );
        set(Field::Name, Value::Text(item.name.clone()));
        if !readable {
            return Ok(document);
        }
        set(
            Field::OrganizationId,
            Value::Text(std::mem::take(&mut metadata.organization_id)),
        );
        set(Field::Notes, Value::Text(item.notes.clone()));
        if sensitive {
            let mut subtitle = Zeroizing::new(
                metadata
                    .subtitle
                    .take()
                    .map(Ok)
                    .unwrap_or_else(|| item.search_subtitle())
                    // One unreadable key must not stop the search of every other item.
                    .unwrap_or_default(),
            );
            set(
                Field::Subtitle,
                Value::Text(if item.kind == Kind::Card {
                    subtitle.replace('*', "")
                } else {
                    std::mem::take(&mut *subtitle)
                }),
            );
        }
        if item.kind == Kind::Login {
            set(Field::LoginUsername, Value::Text(item.username.clone()));
            set(Field::LoginUris, Value::Array(uri_strings(item)));
        }
        metadata
            .field_strings
            .retain(|value| !value.trim_matches(crate::search::whitespace).is_empty());
        set(
            Field::FieldsJoined,
            Value::Text(metadata.field_strings.join(" ")),
        );
        set(
            Field::Fields,
            Value::Array(std::mem::take(&mut metadata.field_strings)),
        );
        let joined = metadata
            .attachment_names
            .iter()
            .map(|name| {
                name.rsplit_once('.')
                    .map_or(name.as_str(), |(stem, _)| stem)
            })
            .filter(|name| !name.trim_matches(crate::search::whitespace).is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        metadata
            .attachment_names
            .retain(|name| !name.trim_matches(crate::search::whitespace).is_empty());
        set(Field::AttachmentsJoined, Value::Text(joined));
        set(
            Field::Attachments,
            Value::Array(std::mem::take(&mut metadata.attachment_names)),
        );
        Ok(document)
    }
}

impl Metadata {
    pub(crate) fn local(item: &Item) -> Self {
        let mut metadata = Self::default();
        for field in item.custom_fields.iter().flatten() {
            metadata.field_strings.push(field.name.clone());
            if field.kind == FieldType::Text
                && let Some(value) = &field.value
            {
                metadata.field_strings.push(value.clone());
            }
        }
        metadata
    }
}

fn uri_strings(item: &Item) -> Vec<String> {
    static PORT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r":([0-9]+)(?:[/?#]|$)").expect("Static source URI port pattern")
    });
    let mut values = Vec::new();
    for row in item.uri_rows() {
        if row.uri.is_empty() {
            continue;
        }
        if row.match_detection != Some(4)
            && let Some(hostname) = crate::search_hostname::hostname(&row.uri)
        {
            values.push(hostname.clone());
            if let Some(port) = PORT.captures(&row.uri).and_then(|capture| capture.get(1)) {
                values.push(format!("{hostname}:{}", port.as_str()));
                values.push(port.as_str().to_owned());
            }
        }
        let mut uri = row.uri.as_str();
        if row.match_detection != Some(4) {
            if let Some((_, rest)) = uri.split_once("://") {
                uri = rest;
            }
            if let Some(index) = uri.find(['?', '&', '#']) {
                uri = &uri[..index];
            }
        }
        values.push(uri.to_owned());
    }
    values
}
