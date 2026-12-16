//! A column of the record a `belongs_to` field points at, shown as if it were
//! one of this resource's own.

use std::{fmt, sync::Arc};

use serde::Serialize;

use crate::{
    repo::Repo,
    resource::{Field, Resource},
};

/// The other resource's way to its table, known once the panel starts.
#[derive(Clone)]
pub(crate) struct Linked(pub Arc<dyn Repo>);

impl fmt::Debug for Linked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Linked")
    }
}

/// Where a [`Field::through`] gets its value.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Through {
    /// This resource's `belongs_to` field, the foreign key to follow.
    pub key: String,
    /// The column of the record it points at.
    pub column: String,
    /// Set by `mount`, to know what the column holds.
    #[serde(skip)]
    pub repo: Option<Linked>,
}

impl Field {
    /// Show `column` of the record the `belongs_to` field `key` points at, and
    /// let it be edited from here. The field's own name is only what it's
    /// called here; its kind says how the value is shown and checked, as for
    /// any column.
    ///
    /// ```ignore
    /// Field::text("author_bio").through("author_id", "bio")
    /// // Shown only:
    /// Field::text("author_name").through("author_id", "name").readonly()
    /// ```
    ///
    /// The user needs to be allowed to read the other resource and see that
    /// column of it; a record they can't reach shows nothing. The values of a
    /// whole page are fetched together. It can be [`sortable`](Field::sortable),
    /// [`searchable`](Field::searchable) and [`filterable`](Field::filterable)
    /// when the column is a plain one of the other table, by a subquery on
    /// `key` that only sees the records the user may reach.
    ///
    /// Saving changes the other record as its own resource would: it needs
    /// the user to be allowed to update it, the record's rules and the
    /// column's checks apply, and the change goes in its history. Both are
    /// saved in one transaction, or neither is. Only a value that differs from
    /// what's stored is sent on, and not together with a change of `key`
    /// itself. A new record can't set it, as there is nothing yet to follow.
    /// Neither resource may use `save_with`.
    #[must_use]
    pub fn through(mut self, key: &str, column: &str) -> Self {
        self.through = Some(Through {
            key: key.to_string(),
            column: column.to_string(),
            repo: None,
        });
        self
    }
}

impl Field {
    /// Where the value is held, to ask what the column is like: the table of
    /// this resource, or that of the record it follows, and the column there.
    pub(crate) fn held_in<'a>(&'a self, own: &'a Arc<dyn Repo>) -> (&'a dyn Repo, &'a str) {
        match &self.through {
            Some(Through {
                column,
                repo: Some(Linked(repo)),
                ..
            }) => (&**repo, column),
            _ => (&**own, &self.key),
        }
    }
}

impl Resource {
    /// Tell each `through` field how to reach the table it follows, given the
    /// way to each resource's table, by name. Only `mount` knows them all.
    pub(crate) fn place_through(&mut self, repos: &[(String, Arc<dyn Repo>)]) {
        let targets: Vec<Option<String>> = self
            .fields
            .iter()
            .map(|field| {
                let through = field.through.as_ref()?;
                let followed = self.fields.iter().find(|f| f.key == through.key)?;
                Some(followed.target.as_ref()?.resource.clone())
            })
            .collect();
        for (field, target) in self.fields.iter_mut().zip(targets) {
            let repo = target.and_then(|name| repos.iter().find(|(n, _)| *n == name));
            if let (Some(through), Some((_, repo))) = (&mut field.through, repo) {
                through.repo = Some(Linked(repo.clone()));
            }
        }
    }
}
