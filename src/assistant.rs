//! Opt-in, read-only assistant backed by a host application's model provider.

use std::{collections::HashSet, future::Future, pin::Pin};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{ActiveAdmin, Field, Kind};

type Reply =
    dyn Fn(AssistantRequest) -> Pin<Box<dyn Future<Output = Option<String>> + Send>> + Send + Sync;

/// An individual turn supplied by the browser.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AssistantRole {
    User,
    Assistant,
}

/// The user's message or a prior reply from this chat.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct AssistantMessage {
    pub role: AssistantRole,
    pub text: String,
}

/// An optional snapshot read under the signed-in user's panel permissions.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum AssistantContext {
    List {
        resource: String,
        label: String,
        rows: Vec<Value>,
        total: Option<u64>,
        more: bool,
    },
    Record {
        resource: String,
        label: String,
        row: Value,
    },
}

/// Input for the host's provider. Treat chat messages and record values as data.
#[derive(Debug)]
#[non_exhaustive]
pub struct AssistantRequest {
    pub user_pid: String,
    pub tenant: Option<String>,
    pub locale: String,
    pub messages: Vec<AssistantMessage>,
    pub context: Option<AssistantContext>,
}

/// A read-only chat and its explicit resource and field declarations.
pub struct Assistant {
    pub(crate) reply: Box<Reply>,
    resources: Vec<(String, Vec<String>)>,
}

impl Assistant {
    /// Use a host callback to return a plain-text answer, or `None` when
    /// the provider cannot answer.
    pub fn new<F, Fut>(reply: F) -> Self
    where
        F: Fn(AssistantRequest) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Option<String>> + Send + 'static,
    {
        Self {
            reply: Box::new(move |input| Box::pin(reply(input))),
            resources: Vec::new(),
        }
    }

    /// Permit a resource to be attached with these record fields.
    #[must_use]
    pub fn resource(mut self, name: &str, fields: &[&str]) -> Self {
        self.resources.push((
            name.into(),
            fields.iter().map(|field| (*field).into()).collect(),
        ));
        self
    }

    pub(crate) fn fields(&self, name: &str) -> Option<&[String]> {
        self.resources
            .iter()
            .find(|(resource, _)| resource == name)
            .map(|(_, fields)| fields.as_slice())
    }

    pub(crate) fn check(&self, active_admin: &ActiveAdmin) -> Result<(), String> {
        let messages = &active_admin.translations[&active_admin.locales[0]];
        if self.resources.is_empty() {
            return Err(messages.t("assistant.no_resources", &[]));
        }
        let mut names = HashSet::new();
        for (name, fields) in &self.resources {
            let resource = active_admin
                .resources
                .iter()
                .find(|resource| &resource.name == name && names.insert(name))
                .ok_or_else(|| messages.t("assistant.invalid_resource", &[("resource", name)]))?;
            if fields.len() > 12 {
                return Err(messages.t("assistant.too_many_fields", &[("resource", name)]));
            }
            let mut seen = HashSet::new();
            for key in fields {
                if !seen.insert(key)
                    || !resource
                        .fields
                        .iter()
                        .any(|field| field.key == *key && shareable(field))
                {
                    return Err(messages.t(
                        "assistant.invalid_field",
                        &[("resource", name), ("field", key)],
                    ));
                }
            }
        }
        Ok(())
    }
}

fn shareable(field: &Field) -> bool {
    (field.on_index || field.on_show)
        && field.through.is_none()
        && field.compute.is_none()
        && !field.virtual_input
        && !field.as_html
        && matches!(
            field.kind,
            Kind::Text
                | Kind::Textarea
                | Kind::Number
                | Kind::Money
                | Kind::Boolean
                | Kind::Select
                | Kind::Status
                | Kind::Date
                | Kind::Datetime
                | Kind::Time
                | Kind::Country
                | Kind::Stars
        )
}

impl ActiveAdmin {
    /// Enable the assistant on authenticated panel pages.
    #[must_use]
    pub fn assistant(mut self, assistant: Assistant) -> Self {
        self.assistant = Some(assistant);
        self
    }
}
