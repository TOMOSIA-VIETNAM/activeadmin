//! HTTP adapter (axum).
//!
//! Serves the panel as a `Router` that any axum-based app can nest under a
//! path, which is what makes plain axum, and not only Loco, work. It will
//! receive today's `web/` module: the JSON API handlers, the error to response
//! mapping and the embedded frontend (`assets`).

use axum::Router;

use crate::{kernel::error::Result, Context, Station};

impl Station {
    /// Add the panel's routes at its configured path, for an app that is not
    /// on Loco. The app signs users in with [`Station::authenticate`] and
    /// [`Station::auth_paths`], and sets [`Station::signing_key`] if it uses
    /// MFA. A Loco app uses [`Station::mount`], which fills those in from its
    /// `AppContext`.
    ///
    /// Fails if nothing signs users in, or if two resources share a name, a field names a column its table
    /// doesn't have, a field is `filterable` but its kind can't be, a computed
    /// field is sortable or searchable, a password is sortable or searchable,
    /// a JSON field is searchable, a `belongs_to` field names a resource that
    /// isn't registered, a `has_many` has no matching `belongs_to`, two
    /// actions, scopes, panels, tabs or cards share a key, a custom filter's key
    /// is also a field's or holds a `.`, a many-to-many names a column its
    /// join table doesn't have, an action asks for a relation, file or
    /// computed field, anything but a resource's `rich_text` takes pictures,
    /// the history table lacks a column, a field names a component or a page is
    /// added but there's no script, two pages share a key or one has a key that
    /// isn't letters, digits, `-` and `_`, or the title isn't a column that may
    /// be shown.
    pub fn mount_with(self, router: Router, context: Context) -> Result<Router> {
        let prepared = self.prepare(&context)?;
        Ok(router.merge(crate::web::router(
            context,
            prepared.station,
            prepared.density,
            prepared.editor_links,
        )))
    }
}
