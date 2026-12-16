use serde::Serialize;

use crate::{Field, Kind, Resource};

/// SQL summary to display for the current page and all matching records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Summary {
    Sum,
    Avg,
    /// Number of non-null values.
    Count,
    Min,
    Max,
}

impl Summary {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Sum => "sum",
            Self::Avg => "avg",
            Self::Count => "count",
            Self::Min => "min",
            Self::Max => "max",
        }
    }
}

impl Field {
    /// Show a figure below this stored Index column. Numeric summaries
    /// require a number field, and count is available for stored fields.
    #[must_use]
    pub fn summary(mut self, measure: Summary) -> Self {
        self.summaries.push(measure);
        self
    }
}

impl Resource {
    pub(crate) fn summary_fields(
        &self,
        scope: Option<&str>,
        except: Option<&str>,
    ) -> Vec<(&str, Summary)> {
        let columns = scope.and_then(|key| self.columns_of_scope(key));
        self.fields
            .iter()
            .filter(|field| {
                let key = field.key.as_str();
                Some(key) != except && columns.as_ref().is_none_or(|keys| keys.contains(&key))
            })
            .flat_map(|field| {
                field
                    .summaries
                    .iter()
                    .map(|&measure| (field.key.as_str(), measure))
            })
            .collect()
    }

    pub(crate) fn check_summaries(&self) -> Result<(), String> {
        for field in self
            .fields
            .iter()
            .filter(|field| !field.summaries.is_empty())
        {
            let invalid = |reason| Err(format!("field `{}`: {reason}", field.key));
            if !field.on_index
                || !field.stored()
                || field.target.is_some()
                || field.kind == Kind::Password
                || field.show_when.is_some()
            {
                return invalid("`summary` needs a stored index field with consistent visibility");
            }
            for (index, &measure) in field.summaries.iter().enumerate() {
                if field.summaries[..index].contains(&measure) {
                    return invalid("a summary can only be declared once per field");
                }
                if measure != Summary::Count
                    && (field.kind != Kind::Number || !self.repo.is_numeric(&field.key))
                {
                    return invalid(
                        "numeric summaries need a stored number field backed by a numeric column",
                    );
                }
            }
        }
        if self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .any(|field| !field.summaries.is_empty())
        {
            return Err("action fields cannot declare list summaries".into());
        }
        Ok(())
    }
}
