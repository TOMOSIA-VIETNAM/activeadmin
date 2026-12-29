//! Hide sequential record ids behind sqids, so a URL doesn't count the rows.

use std::sync::Arc;

use serde_json::{Map, Value};

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;
use crate::{
    id::{listed, IdKind},
    resource::relations,
    resource::{Field, HoldsIds, Kind, Resource},
    Id,
};

/// How record ids are written in URLs and JSON.
///
/// ```ignore
/// ActiveAdmin::new("App").obfuscate_ids(Sqids::default())
/// ```
///
/// The default alphabet and length match the sqids crate. A custom alphabet
/// has to be at least three distinct URL-safe characters; `mount` refuses one
/// that isn't.
#[derive(Clone, Debug)]
pub struct Sqids {
    inner: Result<sqids::Sqids, String>,
    alphabet: String,
    min_length: u8,
}

impl Default for Sqids {
    fn default() -> Self {
        Self {
            inner: Ok(sqids::Sqids::default()),
            alphabet: sqids::DEFAULT_ALPHABET.to_string(),
            min_length: 0,
        }
    }
}

impl Sqids {
    /// Use this alphabet instead of the default. Letters, digits, `-` and `_`.
    #[must_use]
    pub fn alphabet(mut self, alphabet: &str) -> Self {
        self.alphabet = alphabet.to_string();
        self.inner = build(alphabet, self.min_length);
        self
    }

    /// Pad every id to at least this many characters.
    #[must_use]
    pub fn min_length(mut self, length: u8) -> Self {
        self.min_length = length;
        self.inner = match self.inner {
            Ok(_) => build(&self.alphabet, length),
            Err(error) => Err(error),
        };
        self
    }

    pub fn check(&self) -> Result<(), String> {
        self.inner.as_ref().map(|_| ()).map_err(Clone::clone)?;
        if self.alphabet.len() < 3 {
            return Err("the alphabet needs at least 3 characters".into());
        }
        let mut seen = std::collections::HashSet::new();
        for ch in self.alphabet.chars() {
            if !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '_') {
                return Err(format!(
                    "the alphabet may only use letters, digits, `-` and `_`, not `{ch}`"
                ));
            }
            if !seen.insert(ch) {
                return Err("the alphabet has the same character twice".into());
            }
        }
        Ok(())
    }

    fn coder(&self) -> &sqids::Sqids {
        self.inner.as_ref().expect("checked at mount")
    }

    pub fn encode(&self, id: i64) -> Option<String> {
        let n = u64::try_from(id).ok()?;
        self.coder().encode(&[n]).ok()
    }

    /// The number this text stands for, only if encoding it again gives the
    /// same text. A bare `1` is not the id 1.
    pub fn decode(&self, text: &str) -> Option<i64> {
        let numbers = self.coder().decode(text);
        let [n] = numbers.as_slice() else {
            return None;
        };
        let id = i64::try_from(*n).ok()?;
        (self.encode(id).as_deref() == Some(text)).then_some(id)
    }
}

fn build(alphabet: &str, min_length: u8) -> Result<sqids::Sqids, String> {
    sqids::Sqids::builder()
        .alphabet(alphabet.chars().collect())
        .min_length(min_length)
        .build()
        .map_err(|error| error.to_string())
}

/// Shared with every resource once the panel is prepared.
pub type Coder = Arc<Sqids>;

impl Resource {
    /// The id as a URL or a JSON value writes it.
    pub fn address(&self, id: Id) -> String {
        match (self.ids.as_ref(), id) {
            (Some(coder), Id::Int(n)) => coder.encode(n).unwrap_or_else(|| id.to_string()),
            _ => id.to_string(),
        }
    }

    /// An id as JSON writes it to the client: a sqid, else the id itself.
    pub fn shown(&self, id: Id) -> Value {
        match (self.ids.as_ref(), id) {
            (Some(_), Id::Int(_)) => self.address(id).into(),
            _ => id.into(),
        }
    }

    /// An id as the database stores it, never a sqid.
    pub fn stored_id(&self, text: &str) -> Option<Id> {
        self.id_kind()
            .parse(text)
            .filter(|id| self.repo.names_record(*id))
    }

    /// Turn ids the client sent into the numbers the database uses.
    /// A bad id is left as it was, so the usual checks refuse it.
    pub fn reveal_input(&self, resources: &[Resource], input: &mut Map<String, Value>) {
        if self.ids.is_none() {
            return;
        }
        self.reveal_fields(resources, &self.fields, input);
        if let Some(Value::Array(groups)) = input.get_mut("_nested") {
            for group in groups {
                let Some(name) = group.get("resource").and_then(Value::as_str) else {
                    continue;
                };
                let Some(child) = relations::find(resources, name) else {
                    continue;
                };
                let Some(rows) = group.get_mut("rows").and_then(Value::as_array_mut) else {
                    continue;
                };
                for row in rows {
                    if let Some(id) = row.get_mut("id") {
                        reveal_one(child, id);
                    }
                    if let Some(values) = row.get_mut("values").and_then(Value::as_object_mut) {
                        child.reveal_input(resources, values);
                    }
                }
            }
        }
    }

    /// The same for `fields` alone: this resource's, or those of the form of
    /// one of its actions.
    pub fn reveal_fields(
        &self,
        resources: &[Resource],
        fields: &[Field],
        input: &mut Map<String, Value>,
    ) {
        if self.ids.is_none() {
            return;
        }
        for field in fields {
            let Some(value) = input.get_mut(&field.key) else {
                continue;
            };
            match field.kind.holds_ids() {
                HoldsIds::One => {
                    if let Some(target) = field
                        .target
                        .as_ref()
                        .and_then(|target| relations::find(resources, &target.resource))
                    {
                        reveal_one(target, value);
                    }
                }
                HoldsIds::Many => {
                    if let Some(target) = field
                        .target
                        .as_ref()
                        .and_then(|target| relations::find(resources, &target.resource))
                    {
                        if let Value::Array(items) = value {
                            for item in items {
                                reveal_one(target, item);
                            }
                        }
                    }
                }
                HoldsIds::Typed => {
                    if let Some(id) = value.get("id").cloned() {
                        let kind = value.get("type").and_then(Value::as_str).unwrap_or("");
                        if let Some(target) = relations::find(resources, kind) {
                            let mut id = id;
                            reveal_one(target, &mut id);
                            value["id"] = id;
                        }
                    }
                }
                HoldsIds::InItems => each_link(field, value, &mut |part, id| {
                    let target = part.target.as_ref();
                    if let Some(target) =
                        target.and_then(|target| relations::find(resources, &target.resource))
                    {
                        reveal_one(target, id);
                    }
                }),
                HoldsIds::None => {}
            }
        }
    }

    /// Rewrite a list of ids the client sent, in place.
    pub fn reveal_ids(&self, ids: &mut [Value]) {
        for id in ids {
            reveal_one(self, id);
        }
    }

    /// Put sqids on a row the panel is about to send.
    pub fn conceal_row(&self, row: &mut Value) {
        let Some(coder) = self.ids.as_ref() else {
            return;
        };
        let Some(map) = row.as_object_mut() else {
            return;
        };
        if self.id_kind() == IdKind::Int {
            if let Some(id) = map.get_mut("id") {
                conceal_number(coder, id);
            }
        }
        // Ids of other records come as numbers, unless they're strings or
        // UUIDs, which stay as they are even when they're all digits.
        let worded: Vec<String> = map
            .iter()
            .filter(|(_, value)| match value {
                Value::String(_) => true,
                Value::Array(items) => items.iter().any(Value::is_string),
                Value::Object(value) => value.get("id").is_some_and(Value::is_string),
                _ => false,
            })
            .map(|(key, _)| key.clone())
            .collect();
        for field in &self.fields {
            let Some(value) = map.get_mut(&field.key) else {
                continue;
            };
            match field.kind.holds_ids() {
                HoldsIds::One => conceal_number(coder, value),
                HoldsIds::Many => {
                    if let Value::Array(items) = value {
                        for item in items {
                            conceal_number(coder, item);
                        }
                    }
                }
                HoldsIds::Typed => {
                    if let Some(id) = value.get_mut("id") {
                        conceal_number(coder, id);
                    }
                }
                HoldsIds::InItems => {
                    each_link(field, value, &mut |_, id| conceal_number(coder, id));
                }
                HoldsIds::None => {}
            }
        }
        relabel(map.get_mut("_labels"), coder, &worded);
        relabel(map.get_mut("_association_resources"), coder, &worded);
    }
}

/// Call `change` with each `belongs_to` in the items of `value`, that of the
/// list `field`, however deep.
fn each_link(field: &Field, value: &mut Value, change: &mut dyn FnMut(&Field, &mut Value)) {
    for item in value.as_array_mut().into_iter().flatten() {
        let (group, item) = if field.kind == Kind::Blocks {
            let Some(block) = field.block_of(item) else {
                continue;
            };
            (block, item.get_mut("data"))
        } else {
            (field, Some(item))
        };
        let Some(item) = item.and_then(Value::as_object_mut) else {
            continue;
        };
        for part in &group.look.list.fields {
            let Some(value) = item.get_mut(&part.key) else {
                continue;
            };
            if part.is_list() {
                each_link(part, value, change);
            } else if part.kind == Kind::BelongsTo {
                change(part, value);
            }
        }
    }
}

fn reveal_one(resource: &Resource, value: &mut Value) {
    // A string id is sent as it's stored.
    if resource.id_kind() == IdKind::Text {
        return;
    }
    if resource.ids.is_some() && resource.id_kind() == IdKind::Int {
        match value {
            // A cleared field, not an id.
            Value::String(text) if text.is_empty() => {}
            Value::String(text) => {
                if let Some(id) = resource.id(text) {
                    *value = id.into();
                } else {
                    // A leftover string or number would still parse as a stored id.
                    *value = json_bad_id();
                }
            }
            Value::Number(_) => *value = json_bad_id(),
            _ => {}
        }
        return;
    }
    let Some(text) = value.as_str() else {
        return;
    };
    if let Some(id) = resource.id(text) {
        *value = id.into();
    }
}

fn json_bad_id() -> Value {
    Value::Bool(false)
}

fn conceal_number(coder: &Sqids, value: &mut Value) {
    let Some(id) = value.as_i64() else {
        return;
    };
    if let Some(text) = coder.encode(id) {
        *value = text.into();
    }
}

fn relabel(labels: Option<&mut Value>, coder: &Sqids, worded: &[String]) {
    let Some(Value::Object(labels)) = labels else {
        return;
    };
    for (_, names) in labels.iter_mut().filter(|(key, _)| !worded.contains(key)) {
        let Some(names) = names.as_object_mut() else {
            continue;
        };
        let rewritten: Map<String, Value> = names
            .iter()
            .map(|(key, name)| {
                let shown = key
                    .parse::<i64>()
                    .ok()
                    .and_then(|id| coder.encode(id))
                    .unwrap_or_else(|| key.clone());
                (shown, name.clone())
            })
            .collect();
        *names = rewritten;
    }
}

/// Decode belongs-to filters, whose values arrive as query text.
pub fn reveal_filters(resource: &Resource, params: &mut std::collections::HashMap<String, String>) {
    if resource.ids.is_none() {
        return;
    }
    let keys: Vec<String> = resource
        .fields
        .iter()
        .filter(|field| field.kind == Kind::BelongsTo)
        .map(|field| field.key.clone())
        .collect();
    let dynamic: Vec<(String, String)> = params
        .iter()
        .filter(|(name, _)| name.starts_with("df.") && name.ends_with(".field"))
        .filter_map(|(name, field)| {
            let index = name.strip_prefix("df.")?.strip_suffix(".field")?;
            Some((format!("df.{index}.value"), field.clone()))
        })
        .collect();
    // A blank filter asks for nothing, and stays blank.
    for (name, text) in params.iter_mut().filter(|(_, text)| !text.is_empty()) {
        let key = if let Some((_, field)) = dynamic.iter().find(|(value, _)| value == name) {
            field.as_str()
        } else {
            name.strip_prefix("f.")
                .or_else(|| name.strip_prefix("with."))
                .map(|rest| rest.split('.').next().unwrap_or(rest))
                .unwrap_or(name)
        };
        if !keys.iter().any(|field| field == key) {
            continue;
        }
        // A string or a UUID is already what the column holds.
        if resource.repo.id_kind(
            resource
                .fields
                .iter()
                .find(|f| f.key == key)
                .map_or(key, |f| f.column_name()),
        ) != Some(IdKind::Int)
        {
            continue;
        }
        let decoded: Vec<String> = listed(text)
            .map(|one| resource_target_id(resource, &one).unwrap_or_else(|| format!("#{one}")))
            .collect();
        *text = decoded.join(",");
    }
}

fn resource_target_id(resource: &Resource, text: &str) -> Option<String> {
    resource
        .ids
        .as_ref()
        .and_then(|coder| coder.decode(text))
        .map(|id| id.to_string())
}

impl ActiveAdmin {
    pub fn check_obfuscate_ids(&self) -> Result<()> {
        let Some(sqids) = &self.obfuscate_ids else {
            return Ok(());
        };
        sqids
            .check()
            .map_err(|error| Error::Message(format!("activeadmin: `obfuscate_ids`: {error}")))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_alphabet_keeps_the_length_asked_for_first() {
        let coder = super::Sqids::default()
            .min_length(10)
            .alphabet("abcdefghijklmnopqrstuvwxyz");
        assert!(coder.check().is_ok());
        assert_eq!(coder.encode(1).map(|id| id.len()), Some(10));
    }

    use super::*;

    #[test]
    fn a_sqid_is_read_back_and_a_bare_number_is_not() {
        let sqids = Sqids::default();
        let text = sqids.encode(1).unwrap();
        assert_ne!(text, "1");
        assert_eq!(sqids.decode(&text), Some(1));
        assert_eq!(sqids.decode("1"), None);
        assert_eq!(sqids.decode("nope"), None);
    }

    #[test]
    fn a_short_or_repeated_alphabet_is_refused() {
        assert!(Sqids::default().alphabet("ab").check().is_err());
        assert!(Sqids::default().alphabet("aba").check().is_err());
        assert!(Sqids::default().alphabet("ab/").check().is_err());
        assert!(Sqids::default().check().is_ok());
    }
}
