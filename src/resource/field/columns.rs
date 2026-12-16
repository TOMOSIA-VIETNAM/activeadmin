//! What a field's kind asks of its column and its settings.

use crate::resource::{Kind, Resource};

impl Resource {
    /// Why a field doesn't suit its column, or its own settings, if one
    /// doesn't. Only for columns that exist.
    pub(crate) fn bad_fields(&self) -> Option<String> {
        if let Some(wrong) = self.bad_depends() {
            return Some(wrong);
        }
        self.fields.iter().find_map(|field| {
            let key = &field.key;
            let column = field.column_name();
            if let Some(wrong) = field.bad_alias(self.repo.nullable(column).is_some(), &self.fields)
            {
                return Some(format!("field `{key}`: {wrong}"));
            }
            let needs = match field.kind {
                Kind::Time if !self.repo.is_time(column) => Some("a `time`"),
                Kind::Datetime if !field.readonly && self.repo.time_zoned(column).is_none() => {
                    Some("a timestamp")
                }
                Kind::Stamp if self.repo.time_zoned(column).is_none() => Some("a timestamp"),
                Kind::Color | Kind::Status if !self.repo.is_text(column) => Some("a text"),
                Kind::ExternalImage | Kind::Gravatar if !self.repo.is_text(column) => {
                    Some("a text")
                }
                Kind::Country if !self.repo.is_text(column) => Some("a text"),
                Kind::Stars if !self.repo.is_numeric(column) => Some("a numeric"),
                Kind::Money if self.repo.integer_range(column).is_none() => Some("an integer"),
                kind if kind.is_stored_as_json() && !self.repo.is_json(column) => Some("a JSON"),
                _ => None,
            };
            if let Some(needs) = needs.filter(|_| field.stored() || field.column.is_some()) {
                return Some(format!("field `{key}` needs {needs} column"));
            }
            // Not every database can order by JSON.
            if field.kind == Kind::Files && field.sortable {
                return Some(format!("field `{key}`: files can't be `sortable`"));
            }
            if field.kind == Kind::Range && (field.sortable || field.filterable) {
                return Some(format!(
                    "field `{key}`: a range can't be `sortable` or `filterable`"
                ));
            }
            if let Some(wrong) = field.bad_items() {
                return Some(format!("field `{key}`: {wrong}"));
            }
            let wrong = field
                .bad_multiple()
                .or_else(|| field.bad_look())
                .or_else(|| field.bad_source());
            if let Some(wrong) = wrong {
                return Some(format!("field `{key}`: {wrong}"));
            }
            if let Some(wrong) = field.bad_status() {
                return Some(format!("field `{key}`: {wrong}"));
            }
            if let Some(wrong) = field.bad_stamp(self.repo.nullable(key)) {
                return Some(format!("field `{key}` {wrong}"));
            }
            if let Some(wrong) = field.bad_editable() {
                return Some(format!("field `{key}`: {wrong}"));
            }
            let wrong = field
                .bad_tags()
                .map(String::from)
                .or_else(|| field.bad_money(&self.fields))
                .or_else(|| {
                    let in_bulk = self.bulk_fields().any(|k| k == field.key);
                    (field.currency_in.is_some() && in_bulk)
                        .then(|| "it can't be edited in bulk in more than one currency".into())
                })?;
            Some(format!("field `{key}`: {wrong}"))
        })
    }
}
