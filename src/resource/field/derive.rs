use std::{fmt, sync::Arc};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::{i18n::Messages, Field, Kind, Resource};

use super::constraints::Complaint;

#[derive(Clone, Serialize)]
pub(crate) struct Derivation {
    pub(crate) source: String,
    #[serde(skip)]
    generate: Arc<dyn Fn(&str) -> String + Send + Sync>,
}

impl fmt::Debug for Derivation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Derivation")
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

impl Field {
    /// Fill this text field from another input. The form previews the generated
    /// value. The server computes it when creating a record or changing the source.
    #[must_use]
    pub fn derive_from<F>(mut self, source: &str, generate: F) -> Self
    where
        F: Fn(&str) -> String + Send + Sync + 'static,
    {
        self.derivation = Some(Derivation {
            source: source.to_string(),
            generate: Arc::new(generate),
        });
        self
    }
}

impl Resource {
    pub(crate) fn check_derivations(&self) -> Result<(), String> {
        for field in &self.fields {
            let Some(derived) = &field.derivation else {
                continue;
            };
            let form_text = |f: &Field| {
                f.stored()
                    && f.writable()
                    && matches!(f.kind, Kind::Text | Kind::Textarea)
                    && f.translations.is_empty()
                    && self.repo.is_text(&f.key)
                    && f.see.is_none()
                    && f.edit.is_none()
            };
            let source = self.fields.iter().find(|f| f.key == derived.source);
            let source_fits =
                source.is_some_and(|source| source.derivation.is_none() && form_text(source));
            if !source_fits
                || field.kind != Kind::Text
                || !form_text(field)
                || field.inline_editable
                || self.bulk_fields().any(|key| key == field.key)
                || field.component.is_some()
                || field.default.is_some()
                || field.autofocus
                || field.autocomplete.is_some()
                || field.show_when.is_some()
                || field.lock_on_edit
                || field.lock_when.is_some()
            {
                return Err(format!(
                    "field `{}`: `derive_from` needs a generated text field and a different editable text source column (got `{}`)",
                    field.key, derived.source
                ));
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.derivation.is_some())
        {
            return Err(format!(
                "action field `{}` cannot use `derive_from`",
                field.key
            ));
        }
        Ok(())
    }

    pub(crate) fn fill_derivations(
        &self,
        clean: &mut Map<String, Value>,
        errors: &mut Map<String, Value>,
        before: Option<&Value>,
        messages: &Messages,
    ) {
        for field in self.fields.iter().filter(|f| f.writable()) {
            let Some(derived) = &field.derivation else {
                continue;
            };
            let Some(source) = clean.get(&derived.source) else {
                continue;
            };
            if before.is_some_and(|row| &row[&derived.source] == source) {
                continue;
            }
            match self.derived_value(field, derived, source) {
                Ok(value) => {
                    clean.insert(field.key.clone(), value);
                }
                Err(error) => {
                    errors.extend(self.derivation_error(field, error, messages));
                }
            }
        }
    }

    /// A form preview goes through the same field rules as the actual save.
    pub(crate) fn preview_derivation(
        &self,
        field: &Field,
        source: &Field,
        derived: &Derivation,
        value: &Value,
        before: Option<&Value>,
        messages: &Messages,
    ) -> Result<Value, Map<String, Value>> {
        let value = self
            .checked_text(source, value)
            .map_err(|error| self.derivation_error(source, error, messages))?;
        if let Some(row) = before.filter(|row| row[&source.key] == value) {
            return Ok(row[&field.key].clone());
        }
        self.derived_value(field, derived, &value)
            .map_err(|error| self.derivation_error(field, error, messages))
    }

    fn derived_value(
        &self,
        field: &Field,
        derived: &Derivation,
        source: &Value,
    ) -> Result<Value, Complaint> {
        let value = Value::String((derived.generate)(source.as_str().unwrap_or_default()));
        self.checked_text(field, &value)
    }

    fn checked_text(&self, field: &Field, value: &Value) -> Result<Value, Complaint> {
        let parsed = field.parse_input(Some(value), None);
        let nullable = self.repo.nullable(&field.key).unwrap_or(false);
        field.check_value(parsed.as_ref().or(Some(value)), nullable, None)
    }

    fn derivation_error(
        &self,
        field: &Field,
        error: Complaint,
        messages: &Messages,
    ) -> Map<String, Value> {
        let label = messages.field_label(self, field);
        [(field.key.clone(), error.words(messages, &label).into())]
            .into_iter()
            .collect()
    }
}
