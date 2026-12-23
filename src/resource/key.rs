//! Records keyed by several columns together.

use std::collections::HashSet;

use super::{relations, Kind, Resource};
use crate::id::IdKind;
use crate::kernel::error::{Error, Result};
use crate::resource::repeater::every_field;
use crate::ActiveAdmin;

/// The columns of a composite key, for [`Resource::primary_key`]: a tuple of up
/// to four names, or an array or slice of them.
pub struct KeyColumns(Vec<String>);

impl From<&str> for KeyColumns {
    fn from(column: &str) -> Self {
        Self(vec![column.to_string()])
    }
}

impl From<(&str, &str)> for KeyColumns {
    fn from((a, b): (&str, &str)) -> Self {
        Self::from([a, b])
    }
}

impl From<(&str, &str, &str)> for KeyColumns {
    fn from((a, b, c): (&str, &str, &str)) -> Self {
        Self::from([a, b, c])
    }
}

impl From<(&str, &str, &str, &str)> for KeyColumns {
    fn from((a, b, c, d): (&str, &str, &str, &str)) -> Self {
        Self::from([a, b, c, d])
    }
}

impl<const N: usize> From<[&str; N]> for KeyColumns {
    fn from(columns: [&str; N]) -> Self {
        Self::from(&columns[..])
    }
}

impl From<&[&str]> for KeyColumns {
    fn from(columns: &[&str]) -> Self {
        Self(columns.iter().map(ToString::to_string).collect())
    }
}

impl Resource {
    /// The table's records have no `id` column: these columns together are
    /// its primary key.
    ///
    /// ```ignore
    /// Resource::new::<order_items::Entity, order_items::ActiveModel>("order_items", "Items")
    ///     .primary_key(("order_id", "line_no"))
    ///     .field(Field::number("order_id"))
    ///     .field(Field::number("line_no"))
    /// ```
    ///
    /// The panel writes a record's id as the key's values in this order, joined
    /// by `_`, such as `7_2`; inside a string value `_` is written `~1` and `~`
    /// is written `~0`. Read them back with [`Id::parts`](crate::Id::parts).
    ///
    /// The columns must be the entity's own primary key: integers, UUIDs or
    /// strings. Their fields are typed when a record is created and locked
    /// afterwards. Nothing can point at such a resource with one column, so
    /// `mount` refuses a `belongs_to` or `many_to_many` to it. See "Composite
    /// keys" in `docs/getting-started.md`.
    #[must_use]
    pub fn primary_key(mut self, columns: impl Into<KeyColumns>) -> Self {
        let KeyColumns(columns) = columns.into();
        // A custom source can't be keyed; `mount` says so.
        if let Some(repo) = self.repo.keyed(columns.clone()) {
            self.repo = repo;
        }
        self.declared_key = Some(columns);
        self
    }

    /// Why [`Resource::primary_key`], or something declared beside it, won't do.
    pub(crate) fn check_key(&self) -> Result<(), String> {
        let Some(key) = &self.declared_key else {
            return Ok(());
        };
        if self.repo.custom() {
            return Err("custom sources take no `primary_key`: give each record an `id`".into());
        }
        if key.len() < 2 {
            return Err(
                "`primary_key` takes two or more columns. A table keyed by `id` needs none, \
                 and one other column as the key isn't supported: add an `id` column"
                    .into(),
            );
        }
        let columns = self.repo.columns();
        let mut seen = HashSet::new();
        for column in key {
            if !columns.iter().any(|(name, _)| name == column) {
                return Err(format!("`primary_key`: no column `{column}`"));
            }
            if !seen.insert(column) {
                return Err(format!("`primary_key` names `{column}` twice"));
            }
            if self.repo.nullable(column) != Some(false) {
                return Err(format!("`primary_key`: `{column}` is nullable"));
            }
            if self.repo.id_kind(column).is_none() {
                return Err(format!(
                    "`primary_key`: `{column}` must be an integer, a UUID or a string"
                ));
            }
        }
        if columns.iter().any(|(name, _)| name == "id") {
            return Err(
                "`primary_key`: the table has an `id` column, which would be taken for the \
                 record's id"
                    .into(),
            );
        }
        let own = self.repo.primary_key();
        if own.len() != key.len() || own.iter().any(|column| !seen.contains(column)) {
            return Err(format!(
                "`primary_key` must name the entity's primary key: ({})",
                own.join(", ")
            ));
        }
        self.check_beside_key(key)
    }

    /// What a resource with a composite key can't also have.
    fn check_beside_key(&self, key: &[String]) -> Result<(), String> {
        let part = |column: &str| key.iter().any(|one| one == column);
        if self
            .fields
            .iter()
            .any(|f| f.key == "id" || f.column_name() == "id")
        {
            return Err("`id` is made from the composite key, so declare no field for it".into());
        }
        // Each of these keeps a record's whole id in one column.
        let pointed_at = if self.tree.is_some() {
            Some("`tree`")
        } else if !self.has_many.is_empty() {
            Some("`has_many`")
        } else if !self.has_one.is_empty() {
            Some("`has_one`")
        } else if self.fields.iter().any(|f| f.link.is_some()) {
            Some("`many_to_many`")
        } else if self.fields.iter().any(|f| f.tally.is_some()) {
            Some("a count or sum of other records")
        } else {
            None
        };
        if let Some(what) = pointed_at {
            return Err(format!(
                "a resource with a composite key can't have {what}: it needs one column that \
                 holds the record's id. List the other records in their own resource, \
                 or give this table an `id` column"
            ));
        }
        if let Some(path) = self
            .masked_columns
            .iter()
            .find(|path| part(path.split('.').next().unwrap_or_default()))
        {
            return Err(format!(
                "`mask_columns`: `{path}` is part of the key, which the record's id shows"
            ));
        }
        let written = [
            ("reorderable", self.position.as_deref()),
            ("lock_version", self.lock.as_deref()),
            ("drafts", self.drafts.as_ref().map(|d| d.0.as_str())),
            (
                "tree_order",
                self.tree.as_ref().and_then(|t| t.order.as_deref()),
            ),
        ];
        for (what, column) in written {
            if let Some(column) = column.filter(|column| part(column)) {
                return Err(format!(
                    "`{what}` changes `{column}`, which is part of the key and can't change"
                ));
            }
        }
        if let Some(field) = self
            .fields
            .iter()
            .find(|f| f.inline_editable && part(f.column_name()))
        {
            return Err(format!(
                "field `{}` is part of the key, so it can't be `inline_editable`",
                field.key
            ));
        }
        if let Some(column) = self.bulk_fields().find(|column| part(column)) {
            return Err(format!(
                "field `{column}` is part of the key, so it can't be edited in bulk"
            ));
        }
        Ok(())
    }
}

impl ActiveAdmin {
    /// Each composite key is the table's own, and nothing keeps the id of its
    /// records in one column.
    pub(crate) fn check_composite_keys(&self) -> Result<()> {
        let refused = |resource: &Resource, wrong: String| {
            Err(Error::Message(format!(
                "admin resource `{}`: {wrong}",
                resource.name
            )))
        };
        for resource in &self.resources {
            if let Err(wrong) = resource.check_key() {
                return refused(resource, wrong);
            }
        }
        let keyed = |name: &str| {
            relations::find(&self.resources, name).filter(|other| other.declared_key.is_some())
        };
        for resource in &self.resources {
            // An edit of the children inside their parent's form sets the column
            // that says whose they are, which a key can't have set twice.
            for link in &resource.has_many {
                let in_key = keyed(&link.resource).is_some_and(|child| {
                    child
                        .declared_key
                        .iter()
                        .flatten()
                        .any(|column| column == &link.key)
                });
                if link.nested.is_some() && in_key {
                    return refused(
                        resource,
                        format!(
                            "`nested` can't edit `{}`, whose `{}` is part of its composite key; \
                             leave `nested` off and edit them on their own pages",
                            link.resource, link.key
                        ),
                    );
                }
            }
            let actions = resource.actions.iter().flat_map(|action| &action.fields);
            let targets = every_field(&resource.fields)
                .into_iter()
                .map(|(_, field)| field)
                .chain(actions)
                .flat_map(|field| {
                    let any = field.reference.iter().flat_map(|r| &r.targets);
                    let targets = field.target.iter().chain(any);
                    targets.map(move |target| (field, target))
                });
            for (field, target) in targets {
                if keyed(&target.resource).is_some() {
                    return refused(
                        resource,
                        format!(
                            "field `{}` points at `{}`, which has a composite key that no one \
                             column can hold; show the key's columns as ordinary fields, or \
                             give that table an `id` column",
                            field.key, target.resource
                        ),
                    );
                }
            }
        }
        Ok(())
    }

    /// A column that points at a string id has to be able to hold it.
    pub(crate) fn check_string_keys(&self) -> Result<()> {
        for resource in &self.resources {
            for field in &resource.fields {
                if field.kind != Kind::BelongsTo || field.through.is_some() {
                    continue;
                }
                let Some(target) = field
                    .target
                    .as_ref()
                    .and_then(|target| relations::find(&self.resources, &target.resource))
                else {
                    continue;
                };
                let held = resource.repo.id_kind(field.column_name());
                if target.id_kind() == IdKind::Text && held.is_some_and(|held| held != IdKind::Text)
                {
                    return Err(Error::Message(format!(
                        "admin resource `{}`: field `{}` must be a string column to hold the \
                         ids of `{}`",
                        resource.name, field.key, target.name
                    )));
                }
            }
        }
        Ok(())
    }
}
