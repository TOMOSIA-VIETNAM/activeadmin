//! A field with a value of its own for each language.

use serde_json::{Map, Value};

use super::{constraints::Complaint, Field, Kind};
use crate::i18n::Messages;
use crate::resource::Resource;

impl Field {
    /// Keep a value for each of these languages in one JSON column, as
    /// `{"en": "Hello", "vi": "Xin chào"}`. The form has a tab for each. The
    /// first is the default: it's the one `required` asks for, and what a list
    /// shows when there's nothing in the language of the panel.
    ///
    /// ```ignore
    /// Field::text("title").required().translatable(&["en", "vi"])
    /// ```
    ///
    /// For `text`, `textarea`, `markdown` and `rich_text` fields on a JSON
    /// column. Each language is held to the field's other rules, such as
    /// `max_length`. A search looks in every language; it can't be sorted or
    /// filtered, or edited in the list.
    #[must_use]
    pub fn translatable(mut self, languages: &[&str]) -> Self {
        self.translations = languages.iter().map(ToString::to_string).collect();
        self
    }

    /// What's wrong with how the field is translatable, if anything.
    pub(crate) fn bad_translations(&self, resource: &Resource) -> Option<String> {
        if self.translations.is_empty() {
            return None;
        }
        let languages = &self.translations;
        if let Some(at) = languages.iter().position(|l| l.trim().is_empty()) {
            return Some(format!("language {} of `translatable` is empty", at + 1));
        }
        if let Some((at, language)) = languages
            .iter()
            .enumerate()
            .find(|(at, l)| languages[..*at].contains(l))
        {
            return Some(format!(
                "`translatable` names `{language}` twice (language {})",
                at + 1
            ));
        }
        if !matches!(
            self.kind,
            Kind::Text | Kind::Textarea | Kind::Markdown | Kind::RichText
        ) {
            return Some(
                "`translatable` is for `text`, `textarea`, `markdown` and `rich_text` fields"
                    .to_string(),
            );
        }
        if self.through.is_some() || self.virtual_input || self.column.is_some() {
            return Some("`translatable` needs a column of the table itself".to_string());
        }
        if !resource.repo.is_json(&self.key) {
            return Some(format!(
                "`translatable` needs `{}` to be a JSON column",
                self.key
            ));
        }
        if self.sortable || self.filterable || self.inline_editable {
            return Some(
                "a translatable field can't be sortable, filterable or edited in the list"
                    .to_string(),
            );
        }
        if self.constraints.unique.is_some() {
            return Some("a translatable field can't be `unique`".to_string());
        }
        if self.default.is_some() {
            return Some("a translatable field can't have a `default`".to_string());
        }
        None
    }
}

impl Resource {
    /// What's wrong with a translatable field of the resource, if anything.
    pub(crate) fn bad_translatable(&self) -> Option<String> {
        self.fields.iter().find_map(|field| {
            let wrong = field.bad_translations(self)?;
            Some(format!("field `{}`: {wrong}", field.key))
        })
    }

    /// What a translatable field is saved as: the languages that hold
    /// something, each held to the field's rules. A blank default language is
    /// refused when the field is required, or the column can't be empty.
    pub(crate) fn check_translations(
        &self,
        field: &Field,
        sent: Option<&Value>,
        nullable: bool,
        messages: &Messages,
    ) -> Result<Value, Map<String, Value>> {
        let label = messages.field_label(self, field);
        let fail = |label: &str, complaint: Complaint| {
            Map::from_iter([(
                field.key.clone(),
                Value::from(complaint.words(messages, label)),
            )])
        };
        let given = match sent {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(given)) => given.clone(),
            Some(_) => return Err(fail(&label, "errors.invalid".into())),
        };
        if given.keys().any(|k| !field.translations.contains(k)) {
            return Err(fail(&label, "errors.invalid".into()));
        }
        let mut kept = Map::new();
        for (at, language) in field.translations.iter().enumerate() {
            let value = given.get(language);
            let blank = match value {
                None | Some(Value::Null) => true,
                Some(Value::String(text)) => text.trim().is_empty(),
                Some(_) => false,
            };
            if blank {
                // Only the default language can be asked for.
                if at == 0 && (field.required || !nullable) {
                    return Err(fail(
                        &format!("{label} ({language})"),
                        "errors.required".into(),
                    ));
                }
                continue;
            }
            match field.check_value(value, true, None) {
                Ok(Value::String(text)) => {
                    kept.insert(language.clone(), Value::String(text));
                }
                Ok(_) => {}
                Err(complaint) => {
                    return Err(fail(&format!("{label} ({language})"), complaint));
                }
            }
        }
        if kept.is_empty() && nullable {
            return Ok(Value::Null);
        }
        Ok(Value::Object(kept))
    }
}
