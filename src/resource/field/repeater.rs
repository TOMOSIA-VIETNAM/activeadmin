//! A list of items, each a small group of fields, kept as a JSON array of
//! objects in one column. The items of [`blocks`](super::blocks) choose which
//! group, and everything here serves both.

use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{HashMap, HashSet},
};

use serde::Serialize;
use serde_json::{json, Map, Value};

use super::constraints::Complaint;
use super::kept_items::{Held, Pairs};
use crate::i18n::Messages;
use crate::resource::{Field, Kind, Resource};

/// How many lists may be inside one another, the outermost included.
const MAX_DEPTH: usize = 3;

/// What a list's items are, sent to the interface with the field. For
/// `blocks`, the fields are the blocks, each with fields of its own.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Items {
    /// The fields of each item.
    #[serde(rename = "items", skip_serializing_if = "Vec::is_empty")]
    pub(crate) fields: Vec<Field>,
    /// Which of them heads an item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) item_title: Option<String>,
    /// The picture of a block.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) icon: Option<String>,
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
    /// they have anywhere else. One that is `readonly`, which a `datetime` is
    /// until made [`editable`](Field::editable), keeps the value its item was
    /// stored with, and has its default in a new item. Their words are
    /// translated under the list's name:
    /// `resources.{resource}.fields.{list}.{key}`, and likewise `help`,
    /// `placeholders` and `options`. For a list of plain values use [`tags`](Field::tags); for any other JSON,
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
        if self.look.list.item_title.is_some() && !matches!(self.kind, Kind::Repeater | Kind::Block)
        {
            return Some("only a `repeater` or a `Block` has an `item_title`".into());
        }
        if self.kind != Kind::Blocks && items.iter().any(|item| item.kind == Kind::Block) {
            return Some("only `blocks` has a `block`".into());
        }
        if !self.is_list() {
            return None;
        }
        if depth > MAX_DEPTH {
            return Some(format!(
                "`repeater` and `blocks` fields can be {MAX_DEPTH} deep at most"
            ));
        }
        if self.kind == Kind::Blocks {
            return self.bad_blocks(depth);
        }
        if items.is_empty() {
            return Some("a `repeater` needs fields for its items".into());
        }
        self.bad_parts(depth)
    }

    /// Why the fields of one item of a list, or of one block, can't work.
    pub(crate) fn bad_parts(&self, depth: usize) -> Option<String> {
        let items = &self.look.list.fields;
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
        // Kinds that can't be `readonly` in an item: it's held to by comparing
        // values, which these don't send back as they are stored.
        let guarded = self.source.is_some()
            || matches!(
                self.kind,
                Kind::Money
                    | Kind::BelongsTo
                    | Kind::File
                    | Kind::Files
                    | Kind::RichText
                    | Kind::Repeater
                    | Kind::Blocks
            );
        let unsupported = [
            (self.has_column_look(), "customize an index column"),
            (self.derivation.is_some(), "use `derive_from`"),
            (
                self.null_values.is_some(),
                "use `nullable` or `null_values`",
            ),
            (self.autofocus, "use `autofocus`"),
            (self.focal_point.is_some(), "have a `focal_point`"),
            (self.copyable, "be `copyable`"),
            (self.summarizable, "be `summarizable`"),
            (!self.summaries.is_empty(), "declare list summaries"),
            (
                self.searchable_individually,
                "use `searchable_individually`",
            ),
            (self.see.is_some(), "use `visible_if`; put it on the list"),
            (self.edit.is_some(), "use `editable_if`; put it on the list"),
            (
                !self.on_show || !self.on_form,
                "use `hide_on_show` or `hide_on_form`; put it on the list",
            ),
            (!self.depends_on.is_empty(), "use `depends_on`"),
            (self.can_create, "use `can_create`"),
            (guarded && self.readonly, "be `readonly`"),
            (self.lock_on_edit, "use `readonly_on_edit`"),
            (self.lock_when.is_some(), "use `readonly_when`"),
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
            .or_else(|| self.bad_picture().map(String::from))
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

    /// Its value is a list of items.
    pub(crate) fn is_list(&self) -> bool {
        matches!(self.kind, Kind::Repeater | Kind::Blocks)
    }

    /// The field of its items, or the block, called `key`.
    pub(crate) fn part(&self, key: &str) -> Option<&Field> {
        self.look.list.fields.iter().find(|f| f.key == key)
    }

    /// The field that `rest` of an address leads to from this one.
    pub(crate) fn part_at(&self, rest: &str) -> Option<&Field> {
        rest.split('.')
            .filter(|key| !key.is_empty())
            .try_fold(self, Field::part)
    }

    /// What `value`, this column's, holds at `rest` of an address, and where:
    /// `links` with `url` gives each item's, as `links.0.url`. With `blocks`
    /// the address names the block and then its field, as `image.src`, which
    /// is found in the `data` of every item of that type. With nothing left of
    /// the address, `value` itself.
    pub(crate) fn placed_under<'a>(
        &self,
        value: &'a Value,
        rest: &str,
    ) -> Vec<(String, &'a Value)> {
        let mut list = self;
        let mut found = vec![(self.key.clone(), value)];
        let mut keys = rest.split('.').filter(|key| !key.is_empty());
        while let Some(mut key) = keys.next() {
            let mut block = None;
            if list.kind == Kind::Blocks {
                let (Some(chosen), Some(part)) = (list.part(key), keys.next()) else {
                    return Vec::new();
                };
                (block, list, key) = (Some(key), chosen, part);
            }
            let Some(next) = list.part(key) else {
                return Vec::new();
            };
            found = found
                .into_iter()
                .flat_map(|(path, value)| {
                    let items = value.as_array().into_iter().flatten().enumerate();
                    items.filter_map(move |(at, item)| {
                        let item = match block {
                            Some(name) => item.get("data").filter(|_| item["type"] == name)?,
                            None => item,
                        };
                        Some((format!("{path}.{at}.{key}"), item.get(key)?))
                    })
                })
                .collect();
            list = next;
        }
        found
    }

    /// [`placed_under`](Self::placed_under), without saying where.
    pub(crate) fn values_under<'a>(&self, value: &'a Value, rest: &str) -> Vec<&'a Value> {
        self.placed_under(value, rest)
            .into_iter()
            .map(|(_, value)| value)
            .collect()
    }

    /// The paths of the files held at `rest` of this column's address in
    /// `value`, the column's.
    pub(crate) fn files_under<'a>(&self, value: &'a Value, rest: &str) -> Vec<&'a str> {
        let Some(part) = self.part_at(rest) else {
            return Vec::new();
        };
        self.values_under(value, rest)
            .into_iter()
            .flat_map(|value| part.files_in(value))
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

impl Resource {
    /// The field at `address`: one of the resource's, or of the items of one.
    pub(crate) fn field_at(&self, address: &str) -> Option<&Field> {
        if let Some(field) = self.fields.iter().find(|f| f.key == address) {
            return Some(field);
        }
        let (column, rest) = split_address(address);
        self.fields.iter().find(|f| f.key == column)?.part_at(rest)
    }

    /// The fields of the items of every list, however deep.
    pub(crate) fn item_fields(&self) -> impl Iterator<Item = &Field> {
        every_field(&self.fields)
            .into_iter()
            .filter(|(address, field)| address.contains('.') && field.kind != Kind::Block)
            .map(|(_, field)| field)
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
        let files = RefCell::default();
        let pairs = Pairs::of(field, sent, stored);
        let place = Place {
            address: field.key.clone(),
            path: field.key.clone(),
            column: field,
            stored,
            pairs: &pairs,
            held: Held::New,
            files: &files,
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
            let Some(sent) = item.as_object() else {
                errors.extend(refuse("errors.invalid".into()));
                continue;
            };
            let own = |address: String| Place {
                address,
                path: format!("{}.{at}", place.path),
                held: place.pairs.held(field, item),
                ..*place
            };
            if field.kind == Kind::Repeater {
                let place = own(place.address.clone());
                match self.check_item_fields(&place, field, sent, messages) {
                    Ok(clean) => kept.push(Value::Object(clean)),
                    Err(found) => errors.extend(found),
                }
                continue;
            }
            let name = sent.get("type").and_then(Value::as_str).unwrap_or_default();
            // A reference stands for a stored block, which stays as it is, even
            // if its type has been declared again since it was shown.
            let declared = field.part(name).filter(|_| !sent.contains_key("ref"));
            let Some(block) = declared else {
                match place.pairs.stored(item) {
                    Some(stored) => kept.push(stored.clone()),
                    None if name.is_empty() => errors.extend(refuse("errors.invalid".into())),
                    None => {
                        let label = messages.address_label(self, &place.address, field);
                        let kind: String = name.chars().take(60).collect();
                        errors.extend(said(messages.t(
                            "errors.unknown_block",
                            &[("field", &label), ("type", &kind)],
                        )));
                    }
                }
                continue;
            };
            let data = match sent.get("data") {
                None | Some(Value::Null) => Cow::Owned(Map::new()),
                Some(Value::Object(data)) => Cow::Borrowed(data),
                Some(_) => {
                    errors.extend(refuse("errors.invalid".into()));
                    continue;
                }
            };
            let place = own(format!("{}.{name}", place.address));
            match self.check_item_fields(&place, block, &data, messages) {
                Ok(clean) => kept.push(json!({ "type": name, "data": clean })),
                Err(found) => errors.extend(found),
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
            Err(message) => Err(said(message)),
        }
    }

    /// The fields of one item, at `place`: those of `group`, the list or the
    /// block.
    fn check_item_fields(
        &self,
        place: &Place<'_>,
        group: &Field,
        sent: &Map<String, Value>,
        messages: &Messages,
    ) -> Result<Map<String, Value>, Map<String, Value>> {
        let mut clean = Map::new();
        let mut errors = Map::new();
        for part in &group.look.list.fields {
            let place = Place {
                address: format!("{}.{}", place.address, part.key),
                path: format!("{}.{}", place.path, part.key),
                ..*place
            };
            let value = sent.get(&part.key).or(part.default.as_ref());
            match self.check_part(&place, part, value, messages) {
                Ok(value) => {
                    clean.insert(part.key.clone(), value);
                }
                Err(found) => errors.extend(found),
            }
        }
        if errors.is_empty() {
            Ok(clean)
        } else {
            Err(errors)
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
        if part.is_list() {
            return self.check_level(place, part, value, false, messages);
        }
        let refuse = |complaint: Complaint| {
            let label = messages.address_label(self, &place.address, part);
            let message = complaint.words(messages, &label);
            Map::from_iter([(place.path.clone(), message.into())])
        };
        // Never what was sent: that only says which stored item this is.
        if part.readonly {
            return match place.held {
                Held::Stranger if !part.is_untouched_by(value) => {
                    Err(refuse("errors.item_readonly".into()))
                }
                Held::Stored(item) => Ok(item
                    .get(&part.key)
                    .cloned()
                    .unwrap_or_else(|| part.starting_value())),
                Held::New | Held::Stranger => Ok(part.starting_value()),
            };
        }
        // A checkbox is never blank: untouched means "no".
        let nullable = !part.required && part.kind != Kind::Boolean;
        part.check_value(value, nullable, None)
            .and_then(|value| {
                // Only what was uploaded here, as for a field of the record,
                // or what an item already holds: the app may have stored it.
                let strays = part
                    .files_in(&value)
                    .iter()
                    .any(|path| !self.is_upload(&place.address, path) && !place.holds(path));
                if strays {
                    return Err("errors.invalid".into());
                }
                Ok(value)
            })
            .map_err(refuse)
    }
}

/// Where a field of a list being checked is: its address among the fields, and
/// the path to it in what was sent. `column` is the field of the whole list,
/// `stored` what it holds now.
struct Place<'a> {
    address: String,
    path: String,
    column: &'a Field,
    stored: Option<&'a Value>,
    /// Which stored item each item sent stands for.
    pairs: &'a Pairs<'a>,
    /// What the read-only fields of the item this is in are held to.
    held: Held<'a>,
    /// The files stored at each address asked about so far.
    files: &'a RefCell<HashMap<String, HashSet<String>>>,
}

impl Place<'_> {
    /// Whether some stored item holds the file at `path` in this field.
    fn holds(&self, path: &str) -> bool {
        let Some(stored) = self.stored else {
            return false;
        };
        let mut files = self.files.borrow_mut();
        let held = files.entry(self.address.clone()).or_insert_with(|| {
            let rest = split_address(&self.address).1;
            let paths = self.column.files_under(stored, rest);
            paths.into_iter().map(String::from).collect()
        });
        held.contains(path)
    }
}
