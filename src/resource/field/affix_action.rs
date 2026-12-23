//! A button beside a text input that asks the app for a value to fill in.

use std::{fmt, future::Future, pin::Pin, sync::Arc};

use crate::Context;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::{Field, Id, Kind, Resource};

type Run = dyn Fn(FieldActionContext) -> Pin<Box<dyn Future<Output = Result<Value, String>> + Send>>
    + Send
    + Sync;

/// What the app's code gets when someone presses a field's button.
#[non_exhaustive]
pub struct FieldActionContext {
    pub ctx: Context,
    /// Who pressed it.
    pub user_pid: String,
    /// What the form holds now, by field key. Only declared, editable fields.
    pub values: Map<String, Value>,
    /// The record being edited; `None` on a New form.
    pub record: Option<Id>,
}

#[derive(Clone, Serialize)]
pub(crate) struct AffixAction {
    pub(crate) key: String,
    pub(crate) label: String,
    #[serde(skip)]
    pub(crate) run: Arc<Run>,
}

impl fmt::Debug for AffixAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AffixAction")
            .field("key", &self.key)
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

impl AffixAction {
    pub(crate) async fn run(&self, context: FieldActionContext) -> Result<Value, String> {
        (self.run)(context).await
    }
}

impl Field {
    /// A button after the input. Pressing it sends what the form holds now to
    /// `run`; the text or number it returns fills the field, to be saved with
    /// the form like anything typed. `Err` shows its text under the field.
    /// On a text, email or number field.
    ///
    /// ```ignore
    /// Field::text("sku").suffix_action("generate", "Generate", |action| async move {
    ///     let name = action.values["name"].as_str().unwrap_or_default();
    ///     Ok(format!("SKU-{}", name.to_uppercase()).into())
    /// })
    /// ```
    #[must_use]
    pub fn suffix_action<F, Fut>(mut self, key: &str, label: &str, run: F) -> Self
    where
        F: Fn(FieldActionContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Value, String>> + Send + 'static,
    {
        self.affix_action = Some(AffixAction {
            key: key.to_string(),
            label: label.to_string(),
            run: Arc::new(move |context| Box::pin(run(context))),
        });
        self
    }
}

impl Resource {
    pub(crate) fn check_affix_actions(&self) -> Result<(), String> {
        for field in &self.fields {
            let Some(action) = &field.affix_action else {
                continue;
            };
            let key = &field.key;
            if action.key.trim().is_empty()
                || action
                    .key
                    .contains(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            {
                return Err(format!(
                    "field `{key}`: the key of `suffix_action` is letters, digits, `-` and `_`"
                ));
            }
            if action.label.trim().is_empty() {
                return Err(format!("field `{key}`: `suffix_action` has no label"));
            }
            let fits = matches!(field.kind, Kind::Text | Kind::Email | Kind::Number)
                && field.stored()
                && field.writable()
                && field.derivation.is_none()
                && field.component.is_none();
            if !fits {
                return Err(format!(
                    "field `{key}`: `suffix_action` needs an editable text, email or number column"
                ));
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.affix_action.is_some())
        {
            return Err(format!(
                "action field `{}` cannot use `suffix_action`",
                field.key
            ));
        }
        Ok(())
    }
}
