use std::{collections::HashSet, future::Future, sync::Arc};

use serde_json::{Map, Value};

use super::Boxed;
use crate::{i18n::Messages, Context, Field, Id, Kind, Resource};

type Handler = dyn Fn(PageFormRequest) -> Boxed<Result<(), String>> + Send + Sync;

/// Validated input for a standalone page form.
#[non_exhaustive]
pub struct PageFormRequest {
    pub ctx: Context,
    pub user_pid: String,
    pub locale: String,
    pub input: Map<String, Value>,
    /// The readable record used for prefill, when the URL supplied one.
    pub record_id: Option<Id>,
}

/// A form handled by app code, without a model of its own.
#[derive(Clone)]
pub struct PageForm {
    handler: Arc<Handler>,
    pub(crate) fields: Vec<Field>,
    pub(crate) source: Option<Prefill>,
}

#[derive(Clone)]
pub(crate) struct Prefill {
    pub(crate) resource: String,
    pub(crate) fields: Vec<(String, String)>,
}

impl PageForm {
    /// Run `handle` after the page's access and field validation pass.
    pub fn new<F, Fut>(handle: F) -> Self
    where
        F: Fn(PageFormRequest) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), String>> + Send + 'static,
    {
        Self {
            handler: Arc::new(move |request| Box::pin(handle(request))),
            fields: Vec::new(),
            source: None,
        }
    }

    /// Ask for an ordinary scalar field, with no backing column.
    #[must_use]
    pub fn field(mut self, field: Field) -> Self {
        self.fields.push(field);
        self
    }

    /// Given `?record=<id>`, prefill the mapped form fields from a readable
    /// record. Each pair is `(resource field, form field)`.
    #[must_use]
    pub fn prefill_from(mut self, resource: &str, fields: &[(&str, &str)]) -> Self {
        self.source = Some(Prefill {
            resource: resource.to_owned(),
            fields: fields
                .iter()
                .map(|(from, to)| ((*from).into(), (*to).into()))
                .collect(),
        });
        self
    }

    pub(crate) async fn fields_for(&self, ctx: &Context, pid: &str) -> Vec<Field> {
        let mut visible = Vec::new();
        for field in &self.fields {
            if let Some(rule) = &field.see {
                if !rule.passes(ctx, pid).await {
                    continue;
                }
            }
            let mut field = field.clone();
            if let Some(rule) = &field.edit {
                field.readonly |= !rule.passes(ctx, pid).await;
            }
            visible.push(field);
        }
        visible
    }

    pub(crate) async fn submit(&self, request: PageFormRequest) -> Result<(), String> {
        (self.handler)(request).await
    }

    pub(crate) fn check(&self, resources: &[Resource], messages: &Messages) -> Result<(), String> {
        if !self.fields.iter().any(|field| !field.readonly) {
            return Err(messages.t("page_form.no_fields", &[]));
        }
        let invalid = |key: &str| messages.t("page_form.invalid_field", &[("field", key)]);
        let mut seen = HashSet::new();
        for field in &self.fields {
            if !valid_key(&field.key)
                || !seen.insert(&field.key)
                || !matches!(
                    field.kind,
                    Kind::Text
                        | Kind::Textarea
                        | Kind::Email
                        | Kind::Number
                        | Kind::Boolean
                        | Kind::Select
                        | Kind::Date
                        | Kind::Time
                        | Kind::Datetime
                )
                || !field.on_form
                || field.column.is_some()
                || field.through.is_some()
                || field.source.is_some()
                || field.model_enum.is_some()
                || field.choices.is_some()
                || field.virtual_input
                || field.component.is_some()
                || field.derivation.is_some()
                || field.affix_action.is_some()
                || !field.translations.is_empty()
                || field.show_when.is_some()
                || field.lock_when.is_some()
                || field.lock_on_edit
                || field.bad_extended_options(None).is_some()
                || field.bad_picture().is_some()
            {
                return Err(invalid(&field.key));
            }
            if field.kind == Kind::Select {
                let mut options = HashSet::new();
                if field.options.is_empty()
                    || field
                        .options
                        .iter()
                        .any(|option| option.value.is_empty() || !options.insert(&option.value))
                {
                    return Err(invalid(&field.key));
                }
            }
            if field.default.as_ref().is_some_and(|value| {
                field
                    .check_value(
                        Some(value),
                        !field.required && field.kind != Kind::Boolean,
                        None,
                    )
                    .is_err()
            }) {
                return Err(invalid(&field.key));
            }
        }
        if let Some(source) = &self.source {
            let invalid = || {
                messages.t(
                    "page_form.invalid_source",
                    &[("resource", &source.resource)],
                )
            };
            let from = resources
                .iter()
                .find(|resource| resource.name == source.resource)
                .ok_or_else(invalid)?;
            let mut targets = HashSet::new();
            if source.fields.is_empty()
                || source.fields.iter().any(|(key, target)| {
                    !targets.insert(target)
                        || !from
                            .fields
                            .iter()
                            .find(|field| field.key == *key && field.on_show)
                            .zip(self.fields.iter().find(|field| field.key == *target))
                            .is_some_and(|(source, dest)| {
                                source.kind == dest.kind && source.translations.is_empty()
                            })
                })
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

pub(crate) fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
