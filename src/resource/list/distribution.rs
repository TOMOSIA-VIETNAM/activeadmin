use crate::{Field, Kind, Resource};

impl Field {
    /// Show a chart of how often each value occurs across all matching Index rows.
    /// Available for text, select, and status fields with a column in this table.
    #[must_use]
    pub fn summarizable(mut self) -> Self {
        self.summarizable = true;
        self
    }
}

impl Resource {
    pub(crate) fn distribution_field(
        &self,
        key: &str,
        scope: Option<&str>,
        except: Option<&str>,
    ) -> Option<&Field> {
        if Some(key) == except
            || scope
                .and_then(|scope| self.columns_of_scope(scope))
                .is_some_and(|columns| !columns.contains(&key))
        {
            return None;
        }
        self.fields.iter().find(|f| f.key == key && f.summarizable)
    }

    pub(crate) fn check_distributions(&self) -> Result<(), String> {
        for field in self.fields.iter().filter(|field| field.summarizable) {
            let column = field.column_name();
            let compatible = match field.kind {
                Kind::Text => self.repo.is_text(column),
                Kind::Select | Kind::Status => {
                    self.repo.groups_as_text(column) || self.repo.integer_range(column).is_some()
                }
                _ => false,
            };
            let hidden_source = field.column.as_ref().is_some_and(|column| {
                self.fields.iter().any(|source| {
                    &source.key == column
                        && (matches!(source.kind, Kind::Password | Kind::BelongsTo)
                            || source.show_when.is_some())
                })
            });
            if self.singleton
                || !field.on_index
                || !(field.stored() || field.column.is_some())
                || field.show_when.is_some()
                || hidden_source
                || !compatible
            {
                return Err(format!(
                    "field `{}`: `summarizable` needs a text, select or status column shown consistently on the index",
                    field.key
                ));
            }
        }
        if self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .any(|field| field.summarizable)
        {
            return Err("action fields cannot be `summarizable`".into());
        }
        Ok(())
    }
}
