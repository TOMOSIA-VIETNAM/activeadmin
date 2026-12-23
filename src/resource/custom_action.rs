//! Buttons that run your own code on chosen records.

use std::{collections::HashMap, future::Future, pin::Pin, sync::Arc};

use crate::Context;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{
    access::{Gate, When},
    Action, Field, Resource, View,
};
use crate::Id;

/// Most records one background run may cover.
pub(crate) const MOST_RECORDS_IN_BACKGROUND: usize = 10_000;

type Outcome = Result<ActionResult, String>;
type Handler = dyn Fn(ActionContext) -> Pin<Box<dyn Future<Output = Outcome> + Send>> + Send + Sync;

/// What an action sends back when it went well: a message, and if wanted a
/// file for the user or a page to open. For
/// [`CustomAction::with_result`].
///
/// ```ignore
/// Ok(ActionResult::success("Exported").download("report.csv", csv))
/// Ok(ActionResult::success("Drafted").redirect("/admin/orders/12"))
/// ```
#[must_use]
#[derive(Default)]
pub struct ActionResult {
    pub(crate) message: String,
    pub(crate) feedback: Vec<ActionFeedback>,
    pub(crate) redirect: Option<String>,
    /// A file's name and what's in it.
    pub(crate) download: Option<(String, Vec<u8>)>,
    pub(crate) next: Option<(String, Value)>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ActionFeedback {
    pub tone: FeedbackTone,
    pub message: String,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FeedbackTone {
    Success,
    Info,
    Warning,
    Error,
}

impl ActionResult {
    /// A result with no messages. Add feedback in the order it should appear.
    pub fn new() -> Self {
        Self::default()
    }

    /// Open a declared follow-up action for the same records. `state` stays
    /// on the server and becomes the next handler's `ActionContext::state`.
    pub fn next(key: impl Into<String>, state: impl Into<Value>) -> Self {
        Self {
            next: Some((key.into(), state.into())),
            ..Self::default()
        }
    }

    /// Show `message` as success.
    pub fn success(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            ..Self::default()
        }
    }

    /// Append a success notice.
    pub fn succeed(self, message: impl Into<String>) -> Self {
        self.notice(FeedbackTone::Success, message)
    }

    /// Append an informational notice.
    pub fn info(self, message: impl Into<String>) -> Self {
        self.notice(FeedbackTone::Info, message)
    }

    /// Append a warning notice.
    pub fn warn(self, message: impl Into<String>) -> Self {
        self.notice(FeedbackTone::Warning, message)
    }

    /// Append an error notice. Return `Err` from the handler to fail the run.
    pub fn error(self, message: impl Into<String>) -> Self {
        self.notice(FeedbackTone::Error, message)
    }

    /// Clear the action's feedback while keeping its redirect or download.
    pub fn silent(mut self) -> Self {
        self.message.clear();
        self.feedback.clear();
        self
    }

    fn notice(mut self, tone: FeedbackTone, message: impl Into<String>) -> Self {
        let message = message.into();
        if message.trim().is_empty() {
            return self;
        }
        if self.message.is_empty() {
            self.message.clone_from(&message);
        } else if self.feedback.is_empty() {
            self.feedback.push(ActionFeedback {
                tone: FeedbackTone::Success,
                message: self.message.clone(),
            });
        }
        self.feedback.push(ActionFeedback { tone, message });
        self
    }

    /// Then open `to`: a path such as `/admin/orders/12`, or an `http(s)`
    /// address. A page of the panel opens with the message on it; anything
    /// else leaves the panel.
    pub fn redirect(mut self, to: impl Into<String>) -> Self {
        self.redirect = Some(to.into());
        self
    }

    /// Have the user's browser save a file, of at most 10 MiB, as `name`.
    pub fn download(mut self, name: impl Into<String>, bytes: impl Into<Vec<u8>>) -> Self {
        self.download = Some((name.into(), bytes.into()));
        self
    }
}

/// Everything about one run of an action, as [`CustomAction::with_context`]
/// gets it.
#[non_exhaustive]
pub struct ActionContext {
    pub ctx: Context,
    /// Who pressed the button.
    pub user_pid: String,
    /// The language they see the panel in, such as `en`.
    pub locale: String,
    /// The request's headers, names in lower case, without its credentials.
    pub headers: HashMap<String, String>,
    /// The chosen records, which all exist; none for a
    /// [`standalone`](CustomAction::standalone) action.
    pub ids: Vec<Id>,
    /// What was typed into the action's form, by field key.
    pub input: Map<String, Value>,
    /// State passed by the previous action, or null on the first step.
    pub state: Value,
    /// Files submitted as part of this action's form, by field key.
    pub files: HashMap<String, ActionFile>,
    /// The verified parent of the related list, when applicable.
    pub parent: Option<ActionParent>,
}

/// The record that owns a related list and its child field.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct ActionParent {
    pub resource: String,
    pub id: Id,
    pub key: String,
}

/// An uploaded action input. The application decides whether to keep it.
#[non_exhaustive]
pub struct ActionFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Something to do with one or more records, beyond editing them.
///
/// ```ignore
/// CustomAction::new("publish", "Publish", |ctx, ids| async move {
///     publish(&ctx.db, &ids).await.map_err(|e| e.to_string())?;
///     Ok(format!("Published {}", ids.len()))
/// })
/// .confirm()
/// ```
#[derive(Clone)]
pub struct CustomAction {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) icon: Option<String>,
    pub(crate) confirm: bool,
    /// Set by [`CustomAction::destructive`].
    pub(crate) destructive: bool,
    /// Set by [`CustomAction::confirm_text`].
    pub(crate) confirm_text: Option<String>,
    /// Set by [`CustomAction::description`].
    pub(crate) description: Option<String>,
    /// Set by [`CustomAction::confirm_label`].
    pub(crate) confirm_label: Option<String>,
    /// Set by [`CustomAction::wide`].
    pub(crate) wide: bool,
    /// Set by [`CustomAction::closes_on_backdrop`].
    pub(crate) closes_on_backdrop: bool,
    pub(crate) requires: Action,
    /// What to ask for before running.
    pub(crate) fields: Vec<Field>,
    /// Set by [`CustomAction::allowed_if`].
    allowed: Option<Gate>,
    /// Set by [`CustomAction::only_when`].
    when: Option<When>,
    /// Set by [`CustomAction::visible_on`].
    pub(crate) view: Option<View>,
    /// Set by [`CustomAction::standalone`].
    pub(crate) standalone: bool,
    /// Set by [`CustomAction::in_background`].
    pub(crate) background: bool,
    /// Set by [`CustomAction::chunk`].
    pub(crate) chunk: Option<usize>,
    pub(crate) follow_up: bool,
    pub(crate) next_actions: Vec<String>,
    pub(crate) association: Option<(String, String)>,
    handler: Arc<Handler>,
}

impl CustomAction {
    /// `key` appears in URLs, `label` on the button. `run` gets the ids of the
    /// chosen records, which all exist. The text it returns is shown to the
    /// user, as success for `Ok` and as an error for `Err`.
    pub fn new<F, Fut>(key: &str, label: &str, run: F) -> Self
    where
        F: Fn(Context, Vec<Id>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<String, String>> + Send + 'static,
    {
        Self::with_input(key, label, move |ctx, ids, _| run(ctx, ids))
    }

    /// Like [`CustomAction::new`], but `run` also gets what the user typed
    /// into the action's form, by field key. Add the inputs with
    /// [`CustomAction::field`].
    ///
    /// ```ignore
    /// CustomAction::with_input("reject", "Reject", |ctx, ids, input| async move {
    ///     let reason = input["reason"].as_str().unwrap_or_default();
    ///     reject(&ctx.db, &ids, reason).await.map_err(|e| e.to_string())?;
    ///     Ok("Rejected".into())
    /// })
    /// .field(Field::textarea("reason").required())
    /// ```
    pub fn with_input<F, Fut>(key: &str, label: &str, run: F) -> Self
    where
        F: Fn(Context, Vec<Id>, Map<String, Value>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<String, String>> + Send + 'static,
    {
        Self::with_context(key, label, move |a| run(a.ctx, a.ids, a.input))
    }

    /// Like [`CustomAction::new`], but `run` also learns who is running it,
    /// among the rest of [`ActionContext`].
    ///
    /// ```ignore
    /// CustomAction::with_context("approve", "Approve", |action| async move {
    ///     approve(&action.ctx.db, &action.ids, &action.user_pid)
    ///         .await
    ///         .map_err(|e| e.to_string())?;
    ///     Ok("Approved".into())
    /// })
    /// ```
    pub fn with_context<F, Fut>(key: &str, label: &str, run: F) -> Self
    where
        F: Fn(ActionContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<String, String>> + Send + 'static,
    {
        Self::with_result(key, label, move |action| {
            let ran = run(action);
            async move { ran.await.map(ActionResult::success) }
        })
    }

    /// Like [`CustomAction::with_context`], but `run` can send back more than
    /// a message: see [`ActionResult`].
    ///
    /// ```ignore
    /// CustomAction::with_result("invoice", "Invoice", |action| async move {
    ///     let pdf = invoice(&action.ctx.db, &action.ids).await.map_err(|e| e.to_string())?;
    ///     Ok(ActionResult::success("Made").download("invoice.pdf", pdf))
    /// })
    /// ```
    pub fn with_result<F, Fut>(key: &str, label: &str, run: F) -> Self
    where
        F: Fn(ActionContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<ActionResult, String>> + Send + 'static,
    {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            icon: None,
            confirm: false,
            destructive: false,
            confirm_text: None,
            description: None,
            confirm_label: None,
            wide: false,
            closes_on_backdrop: false,
            requires: Action::Update,
            fields: Vec::new(),
            allowed: None,
            when: None,
            view: None,
            standalone: false,
            background: false,
            chunk: None,
            follow_up: false,
            next_actions: Vec::new(),
            association: None,
            handler: Arc::new(move |action| Box::pin(run(action))),
        }
    }

    /// Show a panel icon name or an emoji beside the label.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Run on no record in particular, as an import or a sync does: the button
    /// is at the top of the list and needs nothing picked.
    /// [`ActionContext::ids`] is empty, and the history, which is kept by
    /// record, notes nothing. [`rows`](crate::Resource::rows) has nothing to
    /// limit here, so keep to what the user may touch yourself.
    ///
    /// ```ignore
    /// CustomAction::with_context("sync", "Sync", |action| async move {
    ///     sync(&action.ctx, &action.user_pid).await.map_err(|e| e.to_string())?;
    ///     Ok("Synced".into())
    /// })
    /// .standalone()
    /// ```
    #[must_use]
    pub fn standalone(mut self) -> Self {
        self.standalone = true;
        self
    }

    /// Queue it instead of running it while the user waits: the panel answers
    /// "Queued" at once and shows how far it has got, where it can be
    /// cancelled. For many records, or a slow job, which would otherwise time
    /// out. It may be run on up to 10,000 records at once.
    ///
    /// ```ignore
    /// CustomAction::new("reindex", "Reindex", reindex).in_background()
    /// ```
    ///
    /// It runs in this process, not in a queue that outlives it: a restart
    /// ends the jobs that are running, and what it already did stays done. The
    /// users' rights are checked when they press the button. What `run` hands
    /// over besides the message, a file or a page to open, has nobody to be
    /// handed to, and is dropped. See [`chunk`](CustomAction::chunk).
    #[must_use]
    pub fn in_background(mut self) -> Self {
        self.background = true;
        self
    }

    /// [`in_background`](CustomAction::in_background), with `size` records at a
    /// time: `run` is called once for each batch, in order, with `ids` the
    /// batch. A batch that fails is written down, with its reason, and the
    /// next one goes ahead; cancelling stops after the batch that is running.
    /// Without it, all the records are one batch.
    ///
    /// ```ignore
    /// CustomAction::new("reindex", "Reindex", reindex).chunk(500)
    /// ```
    #[must_use]
    pub fn chunk(mut self, size: usize) -> Self {
        self.background = true;
        self.chunk = Some(size);
        self
    }

    /// Why this can't be run in the background as set up, if it can't.
    pub(crate) fn wrong_background(&self) -> Option<String> {
        match self.chunk {
            Some(size) if !(1..=MOST_RECORDS_IN_BACKGROUND).contains(&size) => Some(format!(
                "has a `chunk` of {size}: it takes 1 to {MOST_RECORDS_IN_BACKGROUND}"
            )),
            Some(_) if self.standalone => {
                Some("is `standalone`, which has no records to cut into batches".to_string())
            }
            _ => None,
        }
    }

    /// Declare a value the form asks for before running.
    #[must_use]
    pub fn field(mut self, field: Field) -> Self {
        self.fields.push(field);
        self
    }

    /// Offer this action only as a step opened by another action.
    #[must_use]
    pub fn follow_up(mut self) -> Self {
        self.follow_up = true;
        self
    }

    /// Declare a possible next action on the same resource.
    #[must_use]
    pub fn then_action(mut self, key: &str) -> Self {
        self.next_actions.push(key.to_owned());
        self
    }

    /// Offer this action only in the named parent's related list.
    #[must_use]
    pub fn in_association(mut self, parent: &str, key: &str) -> Self {
        self.association = Some((parent.to_owned(), key.to_owned()));
        self
    }

    pub(crate) fn meets_parent(&self, parent: Option<&ActionParent>) -> bool {
        self.association.as_ref().is_none_or(|(name, key)| {
            parent.is_some_and(|parent| name == &parent.resource && key == &parent.key)
        })
    }

    /// Ask "are you sure?" before running.
    #[must_use]
    pub fn confirm(mut self) -> Self {
        self.confirm = true;
        self
    }

    /// Mark it as hard to undo: its button is red, and it asks before running.
    #[must_use]
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self.confirm()
    }

    /// Ask the user to type `text`, exactly, before running. The server checks
    /// it too. It guards against a slip, not against anyone: the text is on
    /// the screen.
    ///
    /// ```ignore
    /// CustomAction::new("purge", "Purge", purge)
    ///     .destructive()
    ///     .confirm_text("PURGE")
    /// ```
    #[must_use]
    pub fn confirm_text(mut self, text: &str) -> Self {
        self.confirm_text = Some(text.to_string());
        self.confirm()
    }

    /// Say in the dialog what running it will do. It asks before running.
    /// Translate it with `resources.{resource}.action_descriptions.{key}`.
    #[must_use]
    pub fn description(mut self, text: &str) -> Self {
        self.description = Some(text.to_string());
        self.confirm()
    }

    /// Call the dialog's button that runs it something else than the action.
    /// It asks before running. Translate it with
    /// `resources.{resource}.action_confirm_labels.{key}`.
    #[must_use]
    pub fn confirm_label(mut self, label: &str) -> Self {
        self.confirm_label = Some(label.to_string());
        self.confirm()
    }

    /// A wider dialog, for a longer form. Only for an action that has one.
    #[must_use]
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    /// Close the dialog on a click outside it, which it ignores otherwise.
    /// What was typed is lost. Only for an action that has one.
    #[must_use]
    pub fn closes_on_backdrop(mut self) -> Self {
        self.closes_on_backdrop = true;
        self
    }

    /// Why the dialog's settings make no sense, if they don't.
    pub(crate) fn wrong_dialog(&self) -> Option<&'static str> {
        let blank = |text: &Option<String>| text.as_deref().is_some_and(|t| t.trim().is_empty());
        let asks = self.confirm || !self.fields.is_empty();
        if blank(&self.description) {
            Some("has a blank `description`")
        } else if blank(&self.confirm_label) {
            Some("has a blank `confirm_label`")
        } else if !asks && (self.wide || self.closes_on_backdrop) {
            Some("has no dialog to be `wide` or close: give it `confirm` or a field")
        } else {
            None
        }
    }

    /// The permission needed to run it. [`Action::Update`] unless changed.
    #[must_use]
    pub fn requires(mut self, action: Action) -> Self {
        self.requires = action;
        self
    }

    /// Only users `check` says yes to, given their `pid`, get the button or
    /// may run it. This adds to [`requires`](CustomAction::requires).
    ///
    /// ```ignore
    /// .allowed_if(|ctx, pid| async move { is_editor(&ctx, &pid).await })
    /// ```
    #[must_use]
    pub fn allowed_if<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.allowed = Some(Gate::after(self.allowed.take(), check));
        self
    }

    /// Run only on records `applies` says yes of, as they're stored, with
    /// every column. The button is left out where it wouldn't run, and other
    /// records among those chosen are skipped and counted.
    ///
    /// ```ignore
    /// .only_when(|post| post["status"] == "draft")
    /// ```
    #[must_use]
    pub fn only_when(mut self, applies: impl Fn(&Value) -> bool + Send + Sync + 'static) -> Self {
        self.when = Some(match self.when.take() {
            Some(earlier) => When::new(move |record| earlier.holds(record) && applies(record)),
            None => When::new(applies),
        });
        self
    }

    /// Put the button only above the list ([`View::Index`]) or only on a
    /// record's page ([`View::Show`]). It's where the button is, not a
    /// permission.
    #[must_use]
    pub fn visible_on(mut self, view: View) -> Self {
        self.view = Some(view);
        self
    }

    pub(crate) async fn allows(&self, ctx: &Context, user_pid: &str) -> bool {
        match &self.allowed {
            Some(gate) => gate.passes(ctx, user_pid).await,
            None => true,
        }
    }

    pub(crate) fn applies_to(&self, record: &Value) -> bool {
        self.when.as_ref().is_none_or(|when| when.holds(record))
    }

    /// Why this can't be a standalone action as set up, if it can't.
    pub(crate) fn wrong_standalone(&self) -> Option<&'static str> {
        if !self.standalone {
            None
        } else if self.when.is_some() {
            Some("has no record for `only_when` to judge")
        } else if self.view.is_some() {
            Some("is on the list only, so it takes no `visible_on`")
        } else {
            None
        }
    }

    pub(crate) fn depends_on_record(&self) -> bool {
        self.when.is_some()
    }

    pub(crate) async fn run(&self, action: ActionContext) -> Outcome {
        (self.handler)(action).await
    }
}

impl Resource {
    /// Add a button that runs your code on the records the user picks.
    #[must_use]
    pub fn action(mut self, action: CustomAction) -> Self {
        self.actions.push(action);
        self
    }

    /// Start a new action group. Declare at least one action on either side.
    #[must_use]
    pub fn action_divider(mut self) -> Self {
        self.action_dividers.push(self.actions.len());
        self
    }
}
