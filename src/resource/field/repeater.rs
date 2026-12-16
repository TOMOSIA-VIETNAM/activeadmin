//! A list of items, each a small group of fields, kept as a JSON array of
//! objects in one column.

use serde::Serialize;
use serde_json::{Map, Value};

use super::constraints::Complaint;
use crate::i18n::Messages;
use crate::resource::{Field, Kind, Resource};

/// What a repeater's items are, sent to the interface with the field.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Items {
    /// The fields of each item.
    #[serde(rename = "items", skip_serializing_if = "Vec::is_empty")]
    pub(crate) fields: Vec<Field>,
    /// Which of them heads an item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) item_title: Option<String>,
}

impl Field {
    /// A list of items, each made of `items`, stored as a JSON array of
    /// objects. Items are added, removed and dragged into order in the form;
    /// the record's page shows them as a table. Hidden from the list.
    ///
    /// ```ignore
    /// Field::repeater("links", [Field::text("label").required(), Field::text("url")])
    ///     .min(1)
    ///     .max(10)
    /// ```
    ///
    /// `min` and `max` count items. An item's fields take the kinds `text`,
    /// `textarea`, `email`, `number`, `boolean`, `select`, `date`, `time`,
    /// `datetime`, `tags`, `multi_select`, `code` and `markdown`, with the
    /// rules they have anywhere else. Their words are translated under the
    /// list's name: `resources.{resource}.fields.{list}.{key}`, and likewise
    /// `help`, `placeholders` and `options`. For a list of
    /// plain values use [`tags`](Field::tags); for any other JSON,
    /// [`json`](Field::json).
    pub fn repeater(key: &str, items: impl IntoIterator<Item = Field>) -> Self {
        let mut field = Self::new(key, Kind::Repeater).hide_on_index();
        field.look.list.fields = items.into_iter().collect();
        field
    }

    /// The field of an item whose value heads it in the form, instead of its
    /// number.
    ///
    /// ```ignore
    /// Field::repeater("links", [Field::text("label"), Field::text("url")]).item_title("label")
    /// ```
    #[must_use]
    pub fn item_title(mut self, key: &str) -> Self {
        self.look.list.item_title = Some(key.to_string());
        self
    }

    /// Why the items can't work, if so.
    pub(crate) fn bad_items(&self) -> Option<String> {
        let items = &self.look.list.fields;
        if self.kind != Kind::Repeater {
            return self
                .look
                .list
                .item_title
                .is_some()
                .then(|| "only a `repeater` has an `item_title`".into());
        }
        if items.is_empty() {
            return Some("a `repeater` needs fields for its items".into());
        }
        if let Some(title) = self
            .look
            .list
            .item_title
            .as_ref()
            .filter(|t| items.iter().all(|i| &i.key != *t))
        {
            return Some(format!(
                "`item_title` names `{title}`, which isn't one of the item fields"
            ));
        }
        for (at, item) in items.iter().enumerate() {
            let key = &item.key;
            if key.trim().is_empty() || items[..at].iter().any(|other| other.key == *key) {
                return Some(format!("item field `{key}` needs a key of its own"));
            }
            if !item.kind.can_be_in_an_item() {
                return Some(format!(
                    "item field `{key}` can't be a {:?}; an item takes simple fields only",
                    item.kind
                ));
            }
            if item.has_column_look() {
                return Some(format!(
                    "item field `{key}` cannot customize an index column"
                ));
            }
            if item.derivation.is_some() {
                return Some(format!("item field `{key}` cannot use `derive_from`"));
            }
            if item.null_values.is_some() {
                return Some(format!(
                    "item field `{key}` cannot use `nullable` or `null_values`"
                ));
            }
            if item.autofocus {
                return Some(format!("item field `{key}` cannot use `autofocus`"));
            }
            if let Some(wrong) = item.bad_hints(true, true) {
                return Some(format!("item field `{key}`: {wrong}"));
            }
            if item.copyable {
                return Some(format!("item field `{key}` cannot be `copyable`"));
            }
            if item.summarizable {
                return Some(format!("item field `{key}` cannot be `summarizable`"));
            }
            if !item.summaries.is_empty() {
                return Some(format!("item field `{key}` cannot declare list summaries"));
            }
            if item.link_to_record {
                return Some(format!(
                    "item field `{key}` is not a list column for `link_to_record`"
                ));
            }
            if item.visible_from.is_some() {
                return Some(format!(
                    "item field `{key}` is not a list column for `visible_from`"
                ));
            }
            if item.source.is_some() || item.constraints.unique.is_some() || item.compute.is_some()
            {
                return Some(format!(
                    "item field `{key}` can't be `unique`, computed or take its choices from the app"
                ));
            }
            if item.searchable_individually {
                return Some(format!(
                    "item field `{key}` cannot use `searchable_individually`"
                ));
            }
            if let Some(wrong) = item
                .bad_look()
                .map(String::from)
                .or_else(|| item.bad_constraint())
            {
                return Some(format!("item field `{key}`: {wrong}"));
            }
        }
        None
    }
}

impl Resource {
    /// The items sent for `field`, each checked by its own fields. On failure,
    /// every message by the key it belongs under: the field's own for the
    /// list, `{field}.{index}.{item field}` for a part of an item.
    pub(crate) fn check_items(
        &self,
        field: &Field,
        sent: Option<&Value>,
        nullable: bool,
        messages: &Messages,
    ) -> Result<Value, Map<String, Value>> {
        let label = messages.field_label(self, field);
        let refuse = |complaint: Complaint| {
            let mut errors = Map::new();
            errors.insert(field.key.clone(), complaint.words(messages, &label).into());
            errors
        };
        let list: &[Value] = match sent {
            None | Some(Value::Null) => &[],
            Some(Value::Array(list)) => list,
            Some(_) => return Err(refuse("errors.invalid".into())),
        };
        if let Some(complaint) = field.constraints.check_count(list.len(), field.required) {
            return Err(refuse(complaint));
        }
        if list.is_empty() {
            return Ok(if nullable {
                Value::Null
            } else {
                Value::Array(Vec::new())
            });
        }
        let mut kept = Vec::with_capacity(list.len());
        let mut errors = Map::new();
        for (at, item) in list.iter().enumerate() {
            let Some(item) = item.as_object() else {
                errors.extend(refuse("errors.invalid".into()));
                continue;
            };
            let label = |part: &Field| messages.item_label(self, field, part);
            match super::validation::validate_labelled(
                &field.look.list.fields,
                item,
                messages,
                label,
            ) {
                Ok(clean) => kept.push(Value::Object(clean)),
                Err(found) => {
                    for (key, message) in found {
                        errors.insert(format!("{}.{at}.{key}", field.key), message);
                    }
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        // The app's own rules on the field see the whole list, once each item
        // has passed its own.
        let kept = Value::Array(kept);
        match field.rules.check(&kept) {
            Ok(()) => Ok(kept),
            Err(message) => {
                let mut errors = Map::new();
                errors.insert(field.key.clone(), message.into());
                Err(errors)
            }
        }
    }
}

/// Items for a spreadsheet: `label: Docs, url: /docs; label: Blog, url: /blog`.
pub(crate) fn as_text(items: &[Value]) -> String {
    items
        .iter()
        .filter_map(Value::as_object)
        .map(|item| {
            item.iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| {
                    format!(
                        "{k}: {}",
                        v.as_str().map_or_else(|| v.to_string(), str::to_string)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .collect::<Vec<_>>()
        .join("; ")
}
