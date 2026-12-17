//! How many records each choice of a filter would leave, beside the choice.

use std::collections::HashMap;

use crate::{Field, Kind, Resource};

impl Field {
    /// Show, beside each choice of this field's filter, how many records would
    /// still match if that choice were picked. The count follows the search,
    /// the scope, the other filters and [`rows`](crate::Resource::rows). This
    /// field's own filter is left out, so the other choices stay comparable.
    ///
    /// For a `select` or `status` with [`filterable`](Field::filterable) (or
    /// [`filterable_many`](Field::filterable_many)). Someone who may not see
    /// the field gets no counts, the same as on the record and in its history.
    ///
    /// Each such field runs one grouped count when the list, or a related
    /// list, loads. Leave it off on a table too large for that.
    ///
    /// ```ignore
    /// Field::select("status", &[("draft", "Draft"), ("live", "Live")]).filterable().facets()
    /// ```
    #[must_use]
    pub fn facets(mut self) -> Self {
        self.facets = true;
        self
    }

    /// Groups to read so every declared choice is counted, with room for a
    /// blank and a few values the column holds that are not choices.
    pub(crate) fn facet_limit(&self) -> u64 {
        u64::try_from(self.options.len())
            .unwrap_or(u64::MAX)
            .saturating_add(8)
    }
}

impl Resource {
    pub(crate) fn facet_fields(&self) -> impl Iterator<Item = &Field> {
        self.fields.iter().filter(|field| field.facets)
    }

    /// The list's parameters without this field's own filter, so each of its
    /// choices is counted under the search, the scope and the other filters.
    pub(crate) fn without_own_filter(
        params: &HashMap<String, String>,
        key: &str,
    ) -> HashMap<String, String> {
        let mut others = params.clone();
        others.remove(&format!("f.{key}"));
        others
    }

    /// One count per stored choice. A blank group is dropped; a choice with
    /// no row is simply absent, and the panel shows it as zero.
    pub(crate) fn choice_counts(
        groups: Vec<(Option<String>, i64)>,
    ) -> serde_json::Map<String, serde_json::Value> {
        groups
            .into_iter()
            .filter_map(|(value, count)| value.map(|value| (value, serde_json::Value::from(count))))
            .collect()
    }

    pub(crate) fn check_facets(&self) -> Result<(), String> {
        for field in self.facet_fields() {
            let column = field.column_name();
            let groups = matches!(field.kind, Kind::Select | Kind::Status)
                && (self.repo.groups_as_text(column) || self.repo.integer_range(column).is_some());
            // Counting a password, a relation or a column that is not always
            // there would publish something the record and its history hide.
            let hidden_source = field.column.as_ref().is_some_and(|column| {
                self.fields.iter().any(|source| {
                    &source.key == column
                        && (matches!(source.kind, Kind::Password | Kind::BelongsTo)
                            || source.show_when.is_some())
                })
            });
            if self.singleton
                || !field.filterable
                || !(field.stored() || field.column.is_some())
                || field.show_when.is_some()
                || hidden_source
                || !groups
            {
                return Err(format!(
                    "field `{}`: `facets` needs a filterable select or status column",
                    field.key
                ));
            }
        }
        if self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .any(|field| field.facets)
        {
            return Err("action fields cannot have `facets`".into());
        }
        Ok(())
    }
}
