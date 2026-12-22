//! A list of items, each a small group of fields, kept as a JSON array of
//! objects in one column.

use std::collections::HashSet;

use serde::Serialize;
use serde_json::{Map, Value};

use super::constraints::Complaint;
use crate::i18n::Messages;
use crate::resource::{Field, Kind, Resource};

/// How many repeaters may be inside one another, the outermost included.
const MAX_DEPTH: usize = 3;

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
    /// `textarea`, `email`, `number`, `money`, `boolean`, `select` (and
    /// [`select_from`](Field::select_from)), `belongs_to`, `date`, `time`,
    /// `datetime`, `tags`, `multi_select`, `code`, `markdown`, `rich_text`,
    /// `file`, `files` and `repeater` (three deep at most), with the rules
    /// they have anywhere else. Their words are translated under the list's
    /// name: `resources.{resource}.fields.{list}.{key}`, and likewise `help`,
    /// `placeholders` and `options`. For a list of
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
        self.bad_items_at(1)
    }

    /// [`bad_items`](Self::bad_items) for a list `depth` lists deep.
    fn bad_items_at(&self, depth: usize) -> Option<String> {
        let items = &self.look.list.fields;
        if self.kind != Kind::Repeater {
            return self
                .look
                .list
                .item_title
                .is_some()
                .then(|| "only a `repeater` has an `item_title`".into());
        }
        if depth > MAX_DEPTH {
            return Some(format!("`repeater` fields can be {MAX_DEPTH} deep at most"));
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
            // A dot or a slash would make the address of a field say something
            // else.
            if key.contains(['.', '/']) {
                return Some(format!(
                    "item field `{key}` can't have `.` or `/` in its key"
                ));
            }
            if let Some(wrong) = item.bad_in_an_item(items, depth) {
                return Some(format!("item field `{key}`{wrong}"));
            }
        }
        None
    }

    /// Why this can't be one of the `beside` fields of an item, if it can't,
    /// worded to follow its name.
    fn bad_in_an_item(&self, beside: &[Field], depth: usize) -> Option<String> {
        if !self.kind.can_be_in_an_item() {
            return Some(format!(
                " can't be a {:?}; an item takes simple fields, money, records, files, \
                 formatted text and lists",
                self.kind
            ));
        }
        // Kinds whose `readonly` an item wouldn't hold to. A datetime is
        // read-only until made editable.
        let guarded = self.source.is_some()
            || matches!(
                self.kind,
                Kind::Money
                    | Kind::BelongsTo
                    | Kind::File
                    | Kind::Files
                    | Kind::RichText
                    | Kind::Repeater
            );
        let unsupported = [
            (self.has_column_look(), "customize an index column"),
            (self.derivation.is_some(), "use `derive_from`"),
            (
                self.null_values.is_some(),
                "use `nullable` or `null_values`",
            ),
            (self.autofocus, "use `autofocus`"),
            (self.copyable, "be `copyable`"),
            (self.summarizable, "be `summarizable`"),
            (!self.summaries.is_empty(), "declare list summaries"),
            (
                self.searchable_individually,
                "use `searchable_individually`",
            ),
            (
                self.see.is_some(),
                "use `visible_if`; put it on the repeater",
            ),
            (
                self.edit.is_some(),
                "use `editable_if`; put it on the repeater",
            ),
            (!self.depends_on.is_empty(), "use `depends_on`"),
            (self.can_create, "use `can_create`"),
            (guarded && self.readonly, "be `readonly`"),
            (
                self.holds_files() && self.default.is_some(),
                "have a `default`",
            ),
        ];
        if let Some((_, what)) = unsupported.iter().find(|(used, _)| *used) {
            return Some(format!(" cannot {what}"));
        }
        if self.link_to_record {
            return Some(" is not a list column for `link_to_record`".into());
        }
        if self.visible_from.is_some() {
            return Some(" is not a list column for `visible_from`".into());
        }
        if self.constraints.unique.is_some() || self.compute.is_some() {
            return Some(" can't be `unique` or computed".into());
        }
        if self.file_rule.is_some() && !self.holds_files() {
            return Some(": `authorize_files` is for `Field::file` and `Field::files`".into());
        }
        if self.pictures && self.kind != Kind::RichText {
            return Some(" can't take pictures, only a `rich_text` field can".into());
        }
        self.bad_hints(true, true)
            .map(String::from)
            .or_else(|| self.bad_look().map(String::from))
            .or_else(|| self.bad_source().map(String::from))
            .or_else(|| self.bad_upload_rule())
            .or_else(|| self.bad_money(beside))
            .or_else(|| self.bad_constraint())
            .or_else(|| self.bad_items_at(depth + 1))
            .map(|wrong| format!(": {wrong}"))
    }

    /// Nothing to link to from a field of the items whose target is `hidden`.
    pub(crate) fn hide_item_targets(&mut self, hidden: &HashSet<&str>) {
        for item in &mut self.look.list.fields {
            if item
                .target
                .as_ref()
                .is_some_and(|t| hidden.contains(t.resource.as_str()))
            {
                item.target = None;
            }
            item.hide_item_targets(hidden);
        }
    }

    /// Whether any field of the items, however deep, is one `such`.
    pub(crate) fn any_item(&self, such: fn(&Field) -> bool) -> bool {
        self.look
            .list
            .fields
            .iter()
            .any(|item| such(item) || item.any_item(such))
    }

    /// The paths of the files this field, at `rest` of its address, holds in
    /// `value`, the column's.
    pub(crate) fn files_under<'a>(&self, value: &'a Value, rest: &str) -> Vec<&'a str> {
        values_under(value, rest)
            .into_iter()
            .flat_map(|value| self.files_in(value))
            .collect()
    }
}

/// Each of `fields` and of the fields of their items, with its address: a key,
/// or for a field of items the keys that lead to it, as `links.tags.url`. The
/// address names it where it's uploaded to, chosen for and downloaded from.
pub(crate) fn every_field(fields: &[Field]) -> Vec<(String, &Field)> {
    fn add<'a>(all: &mut Vec<(String, &'a Field)>, under: &str, fields: &'a [Field]) {
        for field in fields {
            let address = format!("{under}{}", field.key);
            let below = format!("{address}.");
            all.push((address, field));
            add(all, &below, &field.look.list.fields);
        }
    }
    let mut all = Vec::new();
    add(&mut all, "", fields);
    all
}

/// The column an address starts at, and what leads on from there.
pub(crate) fn split_address(address: &str) -> (&str, &str) {
    address.split_once('.').unwrap_or((address, ""))
}

/// What `value`, the one of `column`, holds at `rest` of an address, and where:
/// `links` with `url` gives each item's, as `links.0.url`. With nothing left of
/// the address, `value` itself.
pub(crate) fn placed_under<'a>(
    column: &str,
    value: &'a Value,
    rest: &str,
) -> Vec<(String, &'a Value)> {
    let mut found = vec![(column.to_string(), value)];
    for key in rest.split('.').filter(|key| !key.is_empty()) {
        found = found
            .into_iter()
            .flat_map(|(path, value)| {
                let items = value.as_array().into_iter().flatten().enumerate();
                items.filter_map(move |(at, item)| {
                    Some((format!("{path}.{at}.{key}"), item.get(key)?))
                })
            })
            .collect();
    }
    found
}

/// [`placed_under`], without saying where.
pub(crate) fn values_under<'a>(value: &'a Value, rest: &str) -> Vec<&'a Value> {
    placed_under("", value, rest)
        .into_iter()
        .map(|(_, value)| value)
        .collect()
}

impl Resource {
    /// The field at `address`: one of the resource's, or of the items of one.
    pub(crate) fn field_at(&self, address: &str) -> Option<&Field> {
        if let Some(field) = self.fields.iter().find(|f| f.key == address) {
            return Some(field);
        }
        let mut keys = address.split('.');
        let first = keys.next()?;
        keys.try_fold(self.fields.iter().find(|f| f.key == first)?, |list, key| {
            list.look.list.fields.iter().find(|f| f.key == key)
        })
    }

    /// The items sent for `field`, each checked by its own fields. On failure,
    /// every message by the key it belongs under: the field's own for the
    /// list, `{field}.{index}.{item field}` for a part of an item, and so on
    /// for the lists inside. `stored` is what the column holds now.
    pub(crate) fn check_items(
        &self,
        field: &Field,
        sent: Option<&Value>,
        stored: Option<&Value>,
        nullable: bool,
        messages: &Messages,
    ) -> Result<Value, Map<String, Value>> {
        let place = Place {
            address: field.key.clone(),
            path: field.key.clone(),
            stored,
        };
        self.check_level(&place, field, sent, nullable, messages)
    }

    fn check_level(
        &self,
        place: &Place<'_>,
        field: &Field,
        sent: Option<&Value>,
        nullable: bool,
        messages: &Messages,
    ) -> Result<Value, Map<String, Value>> {
        let said = |message: String| {
            let mut errors = Map::new();
            errors.insert(place.path.clone(), message.into());
            errors
        };
        let refuse = |complaint: Complaint| {
            let label = messages.address_label(self, &place.address, field);
            said(complaint.words(messages, &label))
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
            let mut clean = Map::new();
            for part in &field.look.list.fields {
                let place = Place {
                    address: format!("{}.{}", place.address, part.key),
                    path: format!("{}.{at}.{}", place.path, part.key),
                    stored: place.stored,
                };
                let value = item.get(&part.key).or(part.default.as_ref());
                match self.check_part(&place, part, value, messages) {
                    Ok(value) => {
                        clean.insert(part.key.clone(), value);
                    }
                    Err(found) => errors.extend(found),
                }
            }
            kept.push(Value::Object(clean));
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        // The app's own rules on the field see the whole list, once each item
        // has passed its own.
        let kept = Value::Array(kept);
        match field.rules.check(&kept) {
            Ok(()) => Ok(kept),
            Err(message) => Err(said(message)),
        }
    }

    /// One field of one item.
    fn check_part(
        &self,
        place: &Place<'_>,
        part: &Field,
        value: Option<&Value>,
        messages: &Messages,
    ) -> Result<Value, Map<String, Value>> {
        if part.kind == Kind::Repeater {
            return self.check_level(place, part, value, false, messages);
        }
        // A checkbox is never blank: untouched means "no".
        let nullable = !part.required && part.kind != Kind::Boolean;
        part.check_value(value, nullable, None)
            .and_then(|value| {
                // Only what was uploaded here, as for a field of the record,
                // or what an item already holds: the app may have stored it.
                let rest = split_address(&place.address).1;
                let held = place
                    .stored
                    .map_or_else(Vec::new, |column| part.files_under(column, rest));
                let strays = part
                    .files_in(&value)
                    .iter()
                    .any(|path| !self.is_upload(&place.address, path) && !held.contains(path));
                if strays {
                    return Err("errors.invalid".into());
                }
                Ok(value)
            })
            .map_err(|complaint| {
                let label = messages.address_label(self, &place.address, part);
                let message = complaint.words(messages, &label);
                Map::from_iter([(place.path.clone(), message.into())])
            })
    }
}

/// Where a field of a list being checked is: its address among the fields, and
/// the path to it in what was sent. `stored` is what the column holds now.
struct Place<'a> {
    address: String,
    path: String,
    stored: Option<&'a Value>,
}
