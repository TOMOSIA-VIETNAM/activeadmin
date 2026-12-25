use std::cell::OnceCell;

use serde_json::{json, Value};

use activeadmin_core::{i18n::Messages, resource::discreet::TIMESTAMPS, Discreet, Kind, Resource};

pub(super) fn timestamps(
    declared: &Resource,
    readable: &Resource,
    raw: &Value,
) -> Vec<(&'static str, String)> {
    TIMESTAMPS
        .into_iter()
        .filter(|key| {
            // The heading declares the timestamp even without a separate field.
            // A field that the user's resource removed still takes precedence.
            !declared.fields.iter().any(|field| field.key == *key)
                || readable
                    .fields
                    .iter()
                    .any(|field| field.key == *key && field.kind != Kind::Password)
        })
        .filter_map(|key| raw[key].as_str().map(|value| (key, value.to_string())))
        .collect()
}

/// Attach details only to a successful read of an individual record.
pub(super) fn attach(
    resource: &Resource,
    stamps: &[(&str, String)],
    row: &mut Value,
    messages: &Messages,
) {
    let hidden = |key: &str| {
        ["_hidden", "_blank"].into_iter().any(|mark| {
            row[mark]
                .as_array()
                .is_some_and(|keys| keys.iter().any(|item| item == key))
        })
    };
    let link_record = OnceCell::new();
    let items: Vec<_> = resource
        .discreet
        .iter()
        .filter_map(|item| match item {
            Discreet::Id => Some(json!({ "kind": "id" })),
            Discreet::Timestamps => {
                let values: Vec<_> = stamps.iter().filter(|(key, _)| !hidden(key))
                    .map(|(key, value)| json!({ "key": key, "value": value }))
                    .collect();
                (!values.is_empty()).then(|| json!({ "kind": "timestamps", "values": values }))
            }
            Discreet::Link(link) => {
                let url = link.url(|| link_record.get_or_init(|| {
                    Value::Object(row.as_object().into_iter().flatten()
                        .filter(|(key, _)| !key.starts_with('_') && !hidden(key))
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect())
                }))?;
                let label = messages.action_text(resource, "discreet", &link.key, &link.label);
                let label = if label.trim().is_empty() { &link.label } else { &label };
                Some(json!({ "kind": "link", "key": link.key, "label": label, "url": url, "icon": link.icon }))
            }
        })
        .collect();
    if !items.is_empty() {
        row["_discreet"] = json!(items);
    }
}
