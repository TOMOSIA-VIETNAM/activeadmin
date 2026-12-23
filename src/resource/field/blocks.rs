//! A list of blocks of several types, each with fields of its own, kept as a
//! JSON array of `{type, data}` in one column. A block is a field of kind
//! [`Kind::Block`] among those of the list, so what walks the items of a
//! [`repeater`](super::repeater) walks blocks too.
//!
//! A stored block whose type is no longer declared is never shown or lost: it
//! is sent as `{type, unavailable, ref}`, and saving that back keeps it as it
//! was stored.

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::resource::{Field, Kind};

/// One type of block of a [`Field::blocks`].
///
/// A list of fields is a block as it is; [`Block::new`] also lets it have a
/// label, an icon and a title.
///
/// ```ignore
/// Field::blocks("content")
///     .block("heading", [Field::text("text")])
///     .block("image", Block::new([Field::file("src")]).label("Picture").icon("image"))
/// ```
#[derive(Clone, Debug)]
#[must_use]
pub struct Block {
    fields: Vec<Field>,
    label: Option<String>,
    icon: Option<String>,
    item_title: Option<String>,
}

impl Block {
    /// A block made of `fields`.
    pub fn new(fields: impl IntoIterator<Item = Field>) -> Self {
        Self {
            fields: fields.into_iter().collect(),
            label: None,
            icon: None,
            item_title: None,
        }
    }

    /// What the type is called, instead of its name in words.
    pub fn label(mut self, label: &str) -> Self {
        self.label = Some(label.to_string());
        self
    }

    /// A picture beside the label, as [`Resource::icon`](crate::Resource::icon)
    /// takes it.
    pub fn icon(mut self, icon: &str) -> Self {
        self.icon = Some(icon.to_string());
        self
    }

    /// The field whose value heads a block in the form, after its label.
    pub fn item_title(mut self, key: &str) -> Self {
        self.item_title = Some(key.to_string());
        self
    }
}

impl<const N: usize> From<[Field; N]> for Block {
    fn from(fields: [Field; N]) -> Self {
        Self::new(fields)
    }
}

impl From<Vec<Field>> for Block {
    fn from(fields: Vec<Field>) -> Self {
        Self::new(fields)
    }
}

impl Field {
    /// A list of blocks, each of one of the types declared with
    /// [`block`](Field::block), stored as a JSON array of `{type, data}`.
    /// Blocks are added from a menu, also between others, and copied, dragged
    /// into order and removed; the record's page shows them one after another.
    /// Hidden from the list.
    ///
    /// ```ignore
    /// Field::blocks("content")
    ///     .block("heading", [Field::text("text").required()])
    ///     .block("image", [Field::file("src")])
    ///     .max(20)
    /// ```
    ///
    /// `min`, `max` and `validate` are about the whole list, as for a
    /// [`repeater`](Field::repeater), and a block's fields take the kinds and
    /// rules an item's do. A field is reached by the block and its key, as
    /// `content.image.src`. In your locales, a type of block is under
    /// `resources.{resource}.blocks.{list}.{block}`, and its fields are under
    /// `resources.{resource}.fields.{list}.{block}.{field}`.
    pub fn blocks(key: &str) -> Self {
        Self::new(key, Kind::Blocks).hide_on_index()
    }

    /// One type of block of [`blocks`](Field::blocks), called `name` in the
    /// stored JSON.
    #[must_use]
    pub fn block(mut self, name: &str, block: impl Into<Block>) -> Self {
        let block = block.into();
        let mut field = Self::new(name, Kind::Block);
        if let Some(label) = block.label {
            field.label = label;
        }
        field.look.list.fields = block.fields;
        field.look.list.icon = block.icon;
        field.look.list.item_title = block.item_title;
        self.look.list.fields.push(field);
        self
    }

    /// Why the blocks of a list `depth` lists deep can't work, if so.
    pub(crate) fn bad_blocks(&self, depth: usize) -> Option<String> {
        let blocks = &self.look.list.fields;
        if blocks.is_empty() {
            return Some("`blocks` needs at least one `block`".into());
        }
        for (at, block) in blocks.iter().enumerate() {
            let name = &block.key;
            if block.kind != Kind::Block {
                return Some(format!("`{name}` is not a `block`"));
            }
            if name.trim().is_empty() || blocks[..at].iter().any(|other| other.key == *name) {
                return Some(format!("block `{name}` needs a name of its own"));
            }
            if name.contains(['.', '/']) {
                return Some(format!("block `{name}` can't have `.` or `/` in its name"));
            }
            if block.look.list.fields.is_empty() {
                return Some(format!("block `{name}` needs fields"));
            }
            if let Some(wrong) = block.bad_parts(depth) {
                return Some(format!("block `{name}`: {wrong}"));
            }
        }
        None
    }

    /// The block `item` is of, if that type is still declared.
    pub(crate) fn block_of(&self, item: &Value) -> Option<&Field> {
        self.part(item.get("type")?.as_str()?)
    }

    /// Whether the type of the stored block `item` is declared.
    pub(crate) fn declares(&self, item: &Value) -> bool {
        self.block_of(item).is_some()
    }

    /// Whether `sent` is the stored block `stored`: by the reference it was
    /// shown with, or in full.
    pub(crate) fn stands_for(&self, sent: &Value, stored: &Value) -> bool {
        match sent.get("ref") {
            Some(shown) => shown.as_str() == Some(&reference(stored)),
            None => {
                sent.get("type") == stored.get("type") && sent.get("data") == stored.get("data")
            }
        }
    }

    /// Cut `value`, this list's, down to what is declared, at every level. Only
    /// that may leave the server.
    pub(crate) fn keep_declared(&self, value: &mut Value) {
        for item in value.as_array_mut().into_iter().flatten() {
            if self.kind != Kind::Blocks {
                if let Some(item) = item.as_object_mut() {
                    self.keep_parts(item);
                }
                continue;
            }
            let Some(block) = self.block_of(item) else {
                *item = json!({
                    "type": item.get("type").and_then(Value::as_str),
                    "unavailable": true,
                    "ref": reference(item),
                });
                continue;
            };
            let mut data = match item.get_mut("data").map(Value::take) {
                Some(Value::Object(data)) => data,
                _ => Map::new(),
            };
            block.keep_parts(&mut data);
            *item = json!({ "type": block.key, "data": data });
        }
    }

    /// [`keep_declared`](Self::keep_declared) for the fields of one item.
    fn keep_parts(&self, item: &mut Map<String, Value>) {
        item.retain(|key, _| self.part(key).is_some_and(|part| part.see.is_none()));
        for part in self.look.list.fields.iter().filter(|part| part.is_list()) {
            if let Some(inner) = item.get_mut(&part.key) {
                part.keep_declared(inner);
            }
        }
    }
}

/// What a stored block is known by while it can't be read.
fn reference(block: &Value) -> String {
    let digest = Sha256::digest(block.to_string().as_bytes());
    digest[..16].iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::resource::Field;

    #[test]
    fn only_what_is_declared_is_kept_at_every_level() {
        let field = Field::blocks("content")
            .block("links", [Field::repeater("links", [Field::text("url")])]);
        let mut value = json!([
            { "type": "links", "note": "x",
              "data": { "secret": "x", "links": [{ "url": "u", "note": "x" }] } },
            { "type": "gone", "data": { "secret": "x" } },
        ]);
        field.keep_declared(&mut value);
        assert_eq!(
            value[0],
            json!({ "type": "links", "data": { "links": [{ "url": "u" }] } })
        );
        assert_eq!(value[1]["unavailable"], true);
        assert!(value[1].get("data").is_none());
    }
}
