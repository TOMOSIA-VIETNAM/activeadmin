//! Identity shown in the header, and the app's roles for panel diagnostics.

use std::{future::Future, pin::Pin};

use loco_rs::app::AppContext;
use serde::Serialize;

use crate::{Field, Station};

/// The name and optional picture of the person signed in.
pub struct Profile {
    pub name: String,
    pub avatar: Option<String>,
}

impl Profile {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            avatar: None,
        }
    }

    /// Use a same-origin absolute path or an HTTP(S) URL. The panel shows
    /// initials if the URL is invalid or the image fails to load.
    #[must_use]
    pub fn avatar(mut self, url: impl Into<String>) -> Self {
        self.avatar = Some(url.into());
        self
    }

    pub(crate) fn avatar_url(&self) -> Option<&str> {
        let url = self.avatar.as_deref()?.trim();
        if crate::authentication::local_path(url) {
            Some(url)
        } else {
            Field::absolute_image_url(url)
        }
    }
}

/// A staff role from the host app, used for the status page.
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StaffRole {
    Admin,
    Developer,
}

type Lookup<T> = Box<
    dyn Fn(AppContext, String) -> Pin<Box<dyn Future<Output = Option<T>> + Send>> + Send + Sync,
>;

pub(crate) type ProfileLookup = Lookup<Profile>;
pub(crate) type StaffLookup = Lookup<StaffRole>;

impl Station {
    /// Load the signed-in person's profile using the mount context and PID.
    /// A missing name falls back to [`Station::user_name`].
    #[must_use]
    pub fn user_profile<F, Fut>(mut self, lookup: F) -> Self
    where
        F: Fn(AppContext, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Option<Profile>> + Send + 'static,
    {
        self.user_profile = Some(Box::new(move |ctx, pid| Box::pin(lookup(ctx, pid))));
        self
    }

    /// Look up the signed-in person's staff role using the mount context.
    /// Staff can see the configuration status page. An explicit
    /// [`Station::status_page`] rule decides access when configured.
    #[must_use]
    pub fn staff_role<F, Fut>(mut self, lookup: F) -> Self
    where
        F: Fn(AppContext, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Option<StaffRole>> + Send + 'static,
    {
        self.staff_role = Some(Box::new(move |ctx, pid| Box::pin(lookup(ctx, pid))));
        self
    }

    pub(crate) async fn staff_role_of(&self, ctx: &AppContext, pid: &str) -> Option<StaffRole> {
        (self.staff_role.as_ref()?)(ctx.clone(), pid.to_string()).await
    }
}
