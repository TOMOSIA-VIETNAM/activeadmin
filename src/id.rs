//! The primary key of a record, which may be a number, a UUID or a string.

use std::{cmp::Ordering, fmt, hash, str::FromStr};

use sea_orm::{prelude::Uuid, ColumnType};
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// The longest string id, in bytes: the longest email address.
const MAX_TEXT: usize = 254;

/// Path segments after a resource's name that are pages or endpoints of their
/// own. A string id spelled like one is written with a leading `~`. The panel
/// keeps the same list in `frontend/src/lib/ids.ts`, and the CLI in
/// `cli/src/api.rs`.
const RESERVED: &[&str] = &[
    "action",
    "actions",
    "bulk",
    "bulk-delete",
    "calendar",
    "date_hierarchy",
    "delete-impact",
    "derive",
    "export",
    "facets",
    "fields",
    "import",
    "new",
    "options",
    "reorder",
    "single",
    "steps",
    "summary",
    "tree",
    "uploads",
    "views",
];

/// A record's `id`, as a [`CustomAction`](crate::CustomAction) gets it.
///
/// It goes straight into a query: `Column::Id.is_in(ids)`. To use it
/// otherwise, take what's inside with [`Id::as_i64`], [`Id::as_uuid`] or
/// [`Id::as_str`]. A record of a table with a composite key
/// ([`Resource::primary_key`](crate::Resource::primary_key)) is [`Id::Text`]
/// too; [`Id::parts`] gives the values of its key.
///
/// Which variant a record has follows from the type of its `id` column, so a
/// string key `"007"` or one that looks like a UUID is [`Id::Text`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[allow(clippy::large_enum_variant)] // Kept inline, so that `Id` stays `Copy`.
pub enum Id {
    Int(i64),
    Uuid(Uuid),
    Text(TextId),
}

/// The text of a string id, at most 254 bytes. Read it with [`Id::as_str`].
#[derive(Clone, Copy)]
pub struct TextId {
    length: u8,
    bytes: [u8; MAX_TEXT],
}

impl TextId {
    fn new(text: &str) -> Option<Self> {
        if text.is_empty() || text.len() > MAX_TEXT || text.contains('\0') {
            return None;
        }
        let mut bytes = [0; MAX_TEXT];
        bytes[..text.len()].copy_from_slice(text.as_bytes());
        Some(Self {
            length: u8::try_from(text.len()).ok()?,
            bytes,
        })
    }

    fn as_str(&self) -> &str {
        // Only ever filled from a whole `str`.
        std::str::from_utf8(&self.bytes[..usize::from(self.length)]).unwrap_or_default()
    }
}

impl fmt::Debug for TextId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(f)
    }
}

impl PartialEq for TextId {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for TextId {}

impl hash::Hash for TextId {
    fn hash<H: hash::Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl PartialOrd for TextId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TextId {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl Id {
    /// A string id, or `None` for one that can't be used: empty, longer than
    /// 254 bytes, or holding a NUL character.
    #[must_use]
    pub fn text(text: &str) -> Option<Self> {
        TextId::new(text).map(Self::Text)
    }

    #[must_use]
    pub fn as_i64(self) -> Option<i64> {
        match self {
            Self::Int(n) => Some(n),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_uuid(self) -> Option<Uuid> {
        match self {
            Self::Uuid(id) => Some(id),
            _ => None,
        }
    }

    /// The text of a string id.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text.as_str()),
            _ => None,
        }
    }

    /// The id of a record with a composite key, from the values of its key in
    /// the order [`Resource::primary_key`](crate::Resource::primary_key) names
    /// them. For a [`save_with`](crate::Resource::save_with) that made one.
    ///
    /// `None` for fewer than two values, or an id longer than 254 bytes.
    ///
    /// ```
    /// # use activeadmin::Id;
    /// let id = Id::from_parts(&["7", "a_b"]).unwrap();
    /// assert_eq!(id.as_str(), Some("7_a~1b"));
    /// assert_eq!(id.parts().unwrap(), ["7", "a_b"]);
    /// ```
    #[must_use]
    pub fn from_parts<S: AsRef<str>>(parts: &[S]) -> Option<Self> {
        (parts.len() > 1)
            .then(|| Self::text(&join_parts(parts)))
            .flatten()
    }

    /// The values of a composite key, each as text, in the order
    /// [`Resource::primary_key`](crate::Resource::primary_key) names them.
    /// `None` for a number or a UUID. It splits any string id the same way, so
    /// ask only about ids of a resource with a composite key.
    #[must_use]
    pub fn parts(&self) -> Option<Vec<String>> {
        self.as_str().map(split_parts)
    }

    /// An id from JSON whose column isn't known. Nothing is lost: written out
    /// again it reads the same, so [`IdKind::cast`] can still tell what it is.
    pub(crate) fn guess(value: &Value) -> Option<Self> {
        match value {
            Value::Number(n) => n.as_i64().map(Self::Int),
            Value::String(text) => text.parse().ok(),
            _ => None,
        }
    }
}

/// What an `id` column, or one pointing at it, holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IdKind {
    Int,
    Uuid,
    Text,
}

impl IdKind {
    pub(crate) fn of(column: &ColumnType) -> Option<Self> {
        match column {
            ColumnType::TinyInteger
            | ColumnType::SmallInteger
            | ColumnType::Integer
            | ColumnType::BigInteger
            | ColumnType::TinyUnsigned
            | ColumnType::SmallUnsigned
            | ColumnType::Unsigned
            | ColumnType::BigUnsigned => Some(Self::Int),
            ColumnType::Uuid => Some(Self::Uuid),
            ColumnType::Char(_) | ColumnType::String(_) | ColumnType::Text => Some(Self::Text),
            _ => None,
        }
    }

    /// The id `text` writes, in a column of this kind.
    pub(crate) fn parse(self, text: &str) -> Option<Id> {
        match self {
            Self::Int => text.parse().ok().map(Id::Int),
            Self::Uuid => Uuid::parse_str(text).ok().map(Id::Uuid),
            Self::Text => Id::text(text),
        }
    }

    /// The id a JSON value holds, in a column of this kind.
    pub(crate) fn read(self, value: &Value) -> Option<Id> {
        match value {
            Value::Number(n) => self.cast(Id::Int(n.as_i64()?)),
            Value::String(text) => self.parse(text),
            _ => None,
        }
    }

    /// `id`, however it was made, as a column of this kind holds it.
    pub(crate) fn cast(self, id: Id) -> Option<Id> {
        match (self, id) {
            (Self::Int, Id::Int(_)) | (Self::Uuid, Id::Uuid(_)) | (Self::Text, Id::Text(_)) => {
                Some(id)
            }
            (_, Id::Text(text)) => self.parse(text.as_str()),
            (Self::Text, _) => Id::text(&id.to_string()),
            _ => None,
        }
    }
}

/// The parts of a composite key as one id, joined by `_`. Inside a part, `_` is
/// written `~1` and `~` is written `~0`, so that no two keys read the same.
pub(crate) fn join_parts<S: AsRef<str>>(parts: &[S]) -> String {
    let escaped: Vec<String> = parts
        .iter()
        .map(|part| part.as_ref().replace('~', "~0").replace('_', "~1"))
        .collect();
    escaped.join("_")
}

/// The parts [`join_parts`] joined. Text it didn't write gives parts that don't
/// join back into it.
pub(crate) fn split_parts(text: &str) -> Vec<String> {
    text.split('_')
        .map(|part| part.replace("~1", "_").replace("~0", "~"))
        .collect()
}

/// Whether a string id can't stand in a path as it is.
fn needs_escape(id: &str) -> bool {
    id == "." || id == ".." || id.starts_with('~') || RESERVED.contains(&id)
}

/// A string id as one segment of a path, before percent-encoding. The server
/// only reads them: the panel and the CLI write them this way.
#[cfg(test)]
fn to_segment(id: &str) -> String {
    if needs_escape(id) {
        format!("~{id}")
    } else {
        id.to_string()
    }
}

/// A path segment holding a record's id, without the `~` that keeps it apart
/// from pages and endpoints. One with a `~` it doesn't need is left empty,
/// which is no record's id.
pub(crate) struct Segment(String);

impl Segment {
    /// An id already in hand, which needs no reading.
    pub(crate) fn plain(id: String) -> Self {
        Self(id)
    }

    fn read(segment: String) -> Self {
        match segment.strip_prefix('~') {
            Some(rest) if needs_escape(rest) => Self(rest.to_string()),
            Some(_) => Self(String::new()),
            None => Self(segment),
        }
    }
}

impl std::ops::Deref for Segment {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for Segment {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::read)
    }
}

/// Ids in one query parameter are separated by commas, so a comma inside one
/// is written `%2C`, and a percent sign `%25`. Numbers and UUIDs hold neither.
/// `frontend/src/lib/ids.ts` writes them so.
pub(crate) fn listed(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(',')
        .map(|one| one.replace("%2C", ",").replace("%25", "%"))
}

impl FromStr for Id {
    type Err = &'static str;

    /// A number or a UUID when `text` is one, written the usual way; else a
    /// string id.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if let Ok(number) = text.parse::<i64>() {
            if number.to_string() == text {
                return Ok(Self::Int(number));
            }
        }
        if let Ok(uuid) = Uuid::parse_str(text) {
            if uuid.to_string() == text {
                return Ok(Self::Uuid(uuid));
            }
        }
        Self::text(text).ok_or("empty, too long for an id, or holds a NUL")
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(n) => n.fmt(f),
            Self::Uuid(id) => id.fmt(f),
            Self::Text(text) => text.as_str().fmt(f),
        }
    }
}

impl From<i64> for Id {
    fn from(n: i64) -> Self {
        Self::Int(n)
    }
}

impl From<Uuid> for Id {
    fn from(id: Uuid) -> Self {
        Self::Uuid(id)
    }
}

impl From<Id> for sea_orm::Value {
    fn from(id: Id) -> Self {
        match id {
            Id::Int(n) => n.into(),
            Id::Uuid(id) => id.into(),
            Id::Text(text) => text.as_str().to_string().into(),
        }
    }
}

impl From<Id> for Value {
    fn from(id: Id) -> Self {
        match id {
            Id::Int(n) => n.into(),
            Id::Uuid(id) => id.to_string().into(),
            Id::Text(text) => text.as_str().into(),
        }
    }
}

impl Serialize for Id {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Value::from(*self).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        Self::guess(&value).ok_or_else(|| de::Error::custom("not an id"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_says_what_an_id_is() {
        let uuid = "6f1c2a9e-0d8b-4f55-9a53-0a4f3f0f8e11";
        for text in ["007", "7", uuid, "a,b", "a/b"] {
            let id = IdKind::Text.parse(text).unwrap();
            assert_eq!(id.as_str(), Some(text));
            assert_eq!(IdKind::Text.cast(text.parse().unwrap()), Some(id));
        }
        assert_eq!(IdKind::Int.cast("007".parse().unwrap()), Some(Id::Int(7)));
        assert_eq!(IdKind::Int.parse(uuid), None);
        assert_eq!(IdKind::Text.parse(""), None);
        assert_eq!(IdKind::Text.parse(&"a".repeat(255)), None);
        assert!(IdKind::Text.parse(&"a".repeat(254)).is_some());
    }

    #[test]
    fn segments_keep_ids_apart_from_routes() {
        for id in ["new", "tree", ".", "..", "~", "~new", "plain", "a/b"] {
            assert_eq!(&*Segment::read(to_segment(id)), id);
        }
        assert_eq!(to_segment("new"), "~new");
        assert_eq!(&*Segment::read("~plain".into()), "");
    }

    #[test]
    fn a_composite_key_reads_one_way() {
        for parts in [
            ["1", "2"],
            ["a_b", "c"],
            ["a", "b_c"],
            ["~1", "~"],
            ["", "x"],
            ["date", "hierarchy"],
        ] {
            let text = join_parts(&parts);
            assert_eq!(split_parts(&text), parts, "{text}");
        }
        assert_eq!(join_parts(&["a_b", "~"]), "a~1b_~0");
        // It reads like an endpoint, so a path keeps it apart.
        assert_eq!(
            to_segment(&join_parts(&["date", "hierarchy"])),
            "~date_hierarchy"
        );
        assert_eq!(Id::from_parts(&["1"]), None);
    }

    #[test]
    fn a_list_keeps_commas_inside_ids() {
        let ids: Vec<String> = listed("a%2Cb,100%25,%252C").collect();
        assert_eq!(ids, ["a,b", "100%", "%2C"]);
    }
}
