//! A message boxed at the top of a page: a notice, a warning, a link.

use std::{future::Future, pin::Pin, sync::Arc};

use crate::Context;
use serde_json::{json, Value};

use crate::kernel::error::{Error, Result};
use crate::resource::Tone;
use crate::ActiveAdmin;

type Boxed<T> = Pin<Box<dyn Future<Output = T> + Send>>;
type Rule = dyn Fn(Context, String) -> Boxed<bool> + Send + Sync;
type Applies = dyn Fn(&Value) -> bool + Send + Sync;

/// A box of words above a list, a record, or every page. Its words are yours,
/// so write them in the language your users read.
///
/// ```ignore
/// orders::resource()
///     .callout(Callout::warning("Payments are slow today").link("Status page", "https://status.example.com").dismissible())
///     .callout(
///         Callout::error("This order is blocked")
///             .only_when(|order| order["status"] == "blocked"),
///     )
/// ```
#[derive(Clone)]
pub struct Callout {
    tone: Tone,
    text: String,
    link: Option<(String, String)>,
    dismissible: bool,
    rule: Option<Arc<Rule>>,
    applies: Option<Arc<Applies>>,
}

impl Callout {
    fn new(tone: Tone, text: &str) -> Self {
        Self {
            tone,
            text: text.to_string(),
            link: None,
            dismissible: false,
            rule: None,
            applies: None,
        }
    }

    pub fn info(text: &str) -> Self {
        Self::new(Tone::Info, text)
    }

    pub fn success(text: &str) -> Self {
        Self::new(Tone::Success, text)
    }

    pub fn warning(text: &str) -> Self {
        Self::new(Tone::Warning, text)
    }

    pub fn error(text: &str) -> Self {
        Self::new(Tone::Danger, text)
    }

    /// End with a link: an address of this site (`/admin/orders`) or one
    /// starting `https://`.
    #[must_use]
    pub fn link(mut self, label: &str, url: &str) -> Self {
        self.link = Some((label.to_string(), url.to_string()));
        self
    }

    /// Let users close it. The browser remembers they did, until the words change.
    #[must_use]
    pub fn dismissible(mut self) -> Self {
        self.dismissible = true;
        self
    }

    /// Show it only to users this says yes to, given the `pid`; others never
    /// receive it. Without it, everyone let into the panel (or into the
    /// resource it is on) sees it.
    #[must_use]
    pub fn authorize<F, Fut>(mut self, rule: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.rule = Some(Arc::new(move |ctx, pid| Box::pin(rule(ctx, pid))));
        self
    }

    /// Show it only on the pages of records this says yes to, as the API
    /// sends them. Only a [`Resource`](crate::Resource)'s callout can be bound
    /// to its records; it isn't shown above the list.
    #[must_use]
    pub fn only_when(mut self, applies: impl Fn(&Value) -> bool + Send + Sync + 'static) -> Self {
        self.applies = Some(Arc::new(applies));
        self
    }

    pub(crate) fn on_record(&self) -> bool {
        self.applies.is_some()
    }

    pub(crate) fn applies_to(&self, record: &Value) -> bool {
        self.applies.as_ref().is_none_or(|applies| applies(record))
    }

    pub(crate) async fn visible_to(&self, ctx: &Context, pid: &str) -> bool {
        match &self.rule {
            Some(rule) => rule(ctx.clone(), pid.to_string()).await,
            None => true,
        }
    }

    /// What tells it from the others, and from itself in other words, so that
    /// a user who closed it isn't shown the same again, but is shown a new one.
    pub(crate) fn id(&self) -> String {
        // FNV-1a: small, and the same on every run, which a `HashMap` hasher isn't.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let link = self
            .link
            .as_ref()
            .map_or(String::new(), |(l, u)| format!("{l}\0{u}"));
        for byte in format!("{:?}\0{}\0{link}", self.tone, self.text).bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        format!("{hash:016x}")
    }

    pub(crate) fn json(&self) -> Value {
        json!({
            "id": self.id(),
            "tone": self.tone,
            "text": self.text,
            "link": self.link.as_ref().map(|(label, url)| json!({ "label": label, "url": url })),
            "dismissible": self.dismissible,
            "on_record": self.on_record(),
        })
    }

    /// Why this can't be mounted, if it can't. `whole_panel` is whether it
    /// belongs to the panel, which has no records to ask.
    pub(crate) fn wrong(&self, whole_panel: bool) -> Option<String> {
        if self.text.trim().is_empty() {
            return Some("a callout has no words".into());
        }
        if whole_panel && self.on_record() {
            return Some(format!(
                "callout \"{}\" is bound to records with `only_when`, so it belongs to a resource, not to the panel",
                self.text
            ));
        }
        let (label, url) = self.link.as_ref()?;
        if label.trim().is_empty() {
            return Some(format!("callout \"{}\": its link has no label", self.text));
        }
        let ours = url.starts_with('/') && !url.starts_with("//");
        if !(ours || url.starts_with("https://") || url.starts_with("http://")) {
            return Some(format!(
                "callout \"{}\": link `{url}` must be an address of this site (`/admin/...`) or start with https://",
                self.text
            ));
        }
        None
    }
}

/// Of these, the ones this user may see, as the interface takes them.
pub(crate) async fn visible(all: &[Callout], ctx: &Context, pid: &str) -> Vec<Value> {
    let mut seen = Vec::new();
    for callout in all {
        if callout.visible_to(ctx, pid).await {
            seen.push(callout.json());
        }
    }
    seen
}

impl ActiveAdmin {
    pub(crate) fn check_callouts(&self) -> Result<()> {
        for callout in &self.callouts {
            if let Some(wrong) = callout.wrong(true) {
                return Err(Error::Message(format!("activeadmin: {wrong}")));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_id_follows_the_words() {
        let a = Callout::warning("Slow today");
        assert_eq!(a.id(), Callout::warning("Slow today").id());
        assert_ne!(a.id(), Callout::warning("Slow tomorrow").id());
        assert_ne!(a.id(), Callout::error("Slow today").id());
        assert_ne!(
            a.id(),
            Callout::warning("Slow today").link("More", "/x").id()
        );
    }

    #[test]
    fn only_safe_links_are_allowed() {
        let with = |url: &str| Callout::info("Hi").link("More", url).wrong(false);
        assert_eq!(with("/admin/orders"), None);
        assert_eq!(with("https://example.com/a"), None);
        for bad in [
            "javascript:alert(1)",
            "//evil.example",
            "orders",
            "ftp://x",
            "",
        ] {
            assert!(with(bad).is_some(), "{bad:?}");
        }
        assert!(Callout::info("Hi").link(" ", "/a").wrong(false).is_some());
    }

    #[test]
    fn words_are_needed_and_the_panel_has_no_records() {
        assert!(Callout::info("  ").wrong(false).is_some());
        let bound = Callout::info("Hi").only_when(|_| true);
        assert_eq!(bound.wrong(false), None);
        assert!(bound.wrong(true).is_some());
    }
}
