//! Pages of the app's own, inside the panel.

use std::{
    collections::{HashMap, HashSet},
    future::Future,
    pin::Pin,
    sync::Arc,
};

mod form;

pub(crate) use form::{valid_key, Prefill};
pub use form::{PageForm, PageFormRequest};

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;
use crate::{resource::access::Gate, Context};
use serde_json::Value;

type Boxed<T> = Pin<Box<dyn Future<Output = T> + Send>>;
type Load = dyn Fn(PageRequest) -> Boxed<Result<Value, String>> + Send + Sync;

/// What a page's [`Page::load`] is told.
#[non_exhaustive]
pub struct PageRequest {
    pub ctx: Context,
    /// The signed-in user's `pid`.
    pub user_pid: String,
    /// The language they're using, such as `en`.
    pub locale: String,
    /// What the page's script passed to `reload`; empty when it first opens.
    pub params: HashMap<String, String>,
}

/// A page of your own in the panel's menu: a report, a tool. Your data comes
/// from [`Page::load`], and your JavaScript draws it, registered under the
/// same key:
///
/// ```ignore
/// ActiveAdmin::new("My App")
///     .page(Page::new("reports", "Reports").load(|request| async move {
///         let users = users::Entity::find().count(&request.ctx.db).await;
///         Ok(json!({ "users": users.map_err(|e| e.to_string())? }))
///     }))
///     .script(include_str!("admin.js"))
/// ```
///
/// ```js
/// activeadmin.page('reports', {
///   render(el, data) { el.textContent = `${data.users} users`; },
/// });
/// ```
#[derive(Clone)]
pub struct Page {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) group: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) breadcrumbs: Vec<crate::Breadcrumb>,
    pub(crate) parent: Option<String>,
    pub(crate) form: Option<PageForm>,
    pub(crate) load: Option<Arc<Load>>,
    /// `None` shows it to everyone let into the panel.
    rule: Option<Gate>,
}

impl Page {
    /// `key` appears in the address and names the page in your script;
    /// `label` is what the menu calls it.
    pub fn new(key: &str, label: &str) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            group: None,
            icon: None,
            breadcrumbs: Vec::new(),
            parent: None,
            form: None,
            load: None,
            rule: None,
        }
    }

    /// Put it under a heading in the menu, along with resources of the same
    /// group.
    #[must_use]
    pub fn group(mut self, group: &str) -> Self {
        self.group = Some(group.to_string());
        self
    }

    /// The picture before its name in the menu: the name of one the panel draws
    /// (`"box"`, `"users"`, …; see `docs/resources.md`), the address of one your
    /// app serves (`"/static/icons/box.svg"`), or an emoji.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Add a link before this page's own breadcrumb.
    #[must_use]
    pub fn breadcrumb(mut self, crumb: crate::Breadcrumb) -> Self {
        self.breadcrumbs.push(crumb);
        self
    }

    /// Place this page in a root page's subnavigation. Access to both pages is required.
    #[must_use]
    pub fn subpage(mut self, parent: &str) -> Self {
        self.parent = Some(parent.to_owned());
        self
    }

    /// Render a standalone form on this page. Declare a page authorization rule.
    #[must_use]
    pub fn form(mut self, form: PageForm) -> Self {
        self.form = Some(form);
        self
    }

    pub(crate) fn has_rule(&self) -> bool {
        self.rule.is_some()
    }

    /// The data the page's script gets, fetched each time the page opens. An
    /// `Err` is logged, and the page says it couldn't load.
    #[must_use]
    pub fn load<F, Fut>(mut self, load: F) -> Self
    where
        F: Fn(PageRequest) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Value, String>> + Send + 'static,
    {
        self.load = Some(Arc::new(move |request| Box::pin(load(request))));
        self
    }

    /// Offer the page only to some users, given their `pid`. A page runs your
    /// own queries, so resource permissions don't apply to it by themselves.
    #[must_use]
    pub fn authorize<F, Fut>(mut self, rule: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.rule = Some(Gate::after(self.rule.take(), rule));
        self
    }

    pub(crate) async fn visible_to(&self, ctx: &Context, pid: &str) -> bool {
        match &self.rule {
            Some(rule) => rule.passes(ctx, pid).await,
            None => true,
        }
    }

    pub(crate) async fn visible_in(&self, pages: &[Page], ctx: &Context, pid: &str) -> bool {
        if let Some(key) = &self.parent {
            let Some(parent) = pages.iter().find(|page| page.key == *key) else {
                return false;
            };
            if !parent.visible_to(ctx, pid).await {
                return false;
            }
        }
        self.visible_to(ctx, pid).await
    }

    pub(crate) fn has_subpages(&self, pages: &[Page]) -> bool {
        pages
            .iter()
            .any(|child| child.parent.as_deref() == Some(&self.key))
    }

    /// The page's data; `null` if it asks for none.
    pub(crate) async fn data(&self, request: PageRequest) -> Result<Value, String> {
        match &self.load {
            Some(load) => load(request).await,
            None => Ok(Value::Null),
        }
    }
}

impl ActiveAdmin {
    pub(crate) fn check_pages(&self) -> Result<()> {
        let mut pages = HashSet::new();
        for page in &self.pages {
            crate::breadcrumb::check(&page.breadcrumbs)
                .map_err(|error| Error::Message(format!("admin page `{}`: {error}", page.key)))?;
            let messages = &self.translations[&self.locales[0]];
            let wrong =
                |message: String| Error::Message(format!("admin page `{}`: {message}", page.key));
            if !crate::page::valid_key(&page.key) {
                return Err(wrong("needs a key of letters, digits, `-` and `_`".into()));
            }
            if !pages.insert(&page.key) {
                return Err(wrong("is added twice".into()));
            }
            if let Some(key) = &page.parent {
                if key == &page.key
                    || !self
                        .pages
                        .iter()
                        .any(|parent| parent.key == *key && parent.parent.is_none())
                {
                    return Err(wrong(
                        messages.t("page_form.invalid_parent", &[("page", key)]),
                    ));
                }
            }
            if let Some(form) = &page.form {
                if !page.has_rule() || page.load.is_some() {
                    return Err(wrong(messages.t("page_form.invalid_page", &[])));
                }
                form.check(&self.resources, messages).map_err(wrong)?;
            } else if self.scripts.is_empty()
                && (page.load.is_some() || !page.has_subpages(&self.pages))
            {
                return Err(wrong(
                    "has nothing to draw it: add a script with `ActiveAdmin::script`".into(),
                ));
            }
        }
        Ok(())
    }
}
