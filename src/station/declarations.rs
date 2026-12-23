//! What `Station::mount` refuses before serving anything: a wrong declaration
//! stops the app at boot rather than failing on some later request.
//!
//! Each check says what is wrong, in words that name the field or action; the
//! one place that knows which resource it was found in adds that.

use std::collections::{HashMap, HashSet};

use crate::kernel::error::{Error, Result};
use crate::resource::repeater::every_field;

use super::{Station, RESERVED};
use crate::history;
use crate::icon;
use crate::id::IdKind;
use crate::menu::{Face, Item, MenuEntry, Section};
use crate::resource::{relations, Kind, Resource};

impl Station {
    pub(super) fn check_direct_uploads(&self, context: &crate::Context) -> Result<()> {
        let messages = &self.translations[&self.locales[0]];
        let unavailable = self.tenancy.as_ref().map_or_else(
            || context.storage.direct_uploads().is_none(),
            |tenancy| {
                tenancy
                    .tenants
                    .iter()
                    .any(|tenant| tenant.app.storage.direct_uploads().is_none())
            },
        );
        for resource in &self.resources {
            let fields = every_field(&resource.fields).into_iter();
            for (address, field) in fields.filter(|(_, field)| field.direct_upload) {
                let message = if !field.holds_files()
                    || !field.writable()
                    || field.column.is_some()
                    || field.through.is_some()
                    || field.virtual_input
                    || field.size_limit() > crate::direct_uploads::MAX_DIRECT_BYTES
                {
                    "direct_upload.invalid_field"
                } else if unavailable {
                    "direct_upload.unavailable"
                } else {
                    continue;
                };
                return Err(Error::Message(format!(
                    "admin resource `{}`: {}",
                    resource.name,
                    messages.t(message, &[("field", &address)])
                )));
            }
            if let Some(field) = resource
                .actions
                .iter()
                .flat_map(|action| &action.fields)
                .find(|field| field.direct_upload)
            {
                return Err(Error::Message(format!(
                    "admin resource `{}`: {}",
                    resource.name,
                    messages.t("direct_upload.invalid_field", &[("field", &field.key)])
                )));
            }
        }
        Ok(())
    }

    fn check_realtime(&self) -> Result<()> {
        let Some(realtime) = &self.realtime else {
            return Ok(());
        };
        let day = std::time::Duration::from_secs(24 * 60 * 60);
        let wrong = if realtime.streams_per_user == 0 {
            "`streams_per_user` must be at least 1"
        } else if realtime.recheck.is_zero() || realtime.recheck > day {
            "`recheck_every` must be more than zero and at most a day"
        } else {
            return Ok(());
        };
        Err(Error::Message(format!(
            "admin station: `realtime`: {wrong}"
        )))
    }

    /// Catch typos at boot rather than on first use.
    pub(super) fn check_declarations(&self) -> Result<()> {
        self.context_factory
            .as_ref()
            .map_err(|message| Error::Message(format!("admin station: {message}")))?;
        if let Some(tenancy) = &self.tenancy {
            tenancy
                .check()
                .map_err(|error| Error::Message(format!("admin station: {error}")))?;
        }
        self.check_notice_timeout()?;
        self.check_display()?;
        self.check_callouts()?;
        self.check_home()?;
        self.check_cards()?;
        self.check_dashboards()?;
        self.check_pages()?;
        self.check_menu()?;
        self.check_clusters()?;
        crate::breadcrumb::check(self.breadcrumbs.as_deref().unwrap_or_default())
            .map_err(|error| Error::Message(format!("admin station: {error}")))?;
        self.check_history()?;
        self.check_realtime()?;
        // Before the checks that would blame the column pointing at one.
        self.check_composite_keys()?;
        self.check_string_keys()?;
        self.check_webhooks()?;
        if !self.webhooks.is_empty() && self.webhook_sender.is_none() {
            return Err(Error::Message(
                "admin `webhook` needs `Station::mount`, in a Loco app".into(),
            ));
        }
        if let Some(repo) = &self.comments {
            Self::check_table(&crate::comments::TABLE, &**repo)?;
            if !repo
                .integer_range("id")
                .is_some_and(|(_, max)| max <= i64::MAX.into())
            {
                return Err(Error::Message(
                    self.translations[&self.locales[0]].t("comments.invalid_id", &[]),
                ));
            }
        }
        if self.explicit_authorization && self.roles.is_some() {
            return Err(Error::Message(
                "admin `explicit_authorization` isn't for a panel with `roles`: \
                 what no role allows is refused already"
                    .into(),
            ));
        }
        self.check_saved_views()?;
        if let Some(notifications) = &self.notifications {
            notifications.check().map_err(Error::Message)?;
        }
        self.check_edit_locks()?;
        self.check_versions()?;
        self.check_mfa()?;
        self.check_impersonate()?;
        self.check_obfuscate_ids()?;
        self.check_embed()?;
        self.check_roles()?;
        let mut names = HashSet::new();
        let mut types: Vec<&crate::Resource> = Vec::new();
        for resource in &self.resources {
            if resource.name == "status" {
                let declaration = if self.status_page.is_some() {
                    Some("status_page")
                } else {
                    self.staff_role.as_ref().map(|_| "staff_role")
                };
                if let Some(declaration) = declaration {
                    return Err(Error::Message(format!(
                        "admin resource `status` conflicts with `Station::{declaration}`"
                    )));
                }
            }
            if RESERVED.contains(&resource.name.as_str()) {
                return Err(Error::Message(format!(
                    "admin resource `{}` has a name the panel serves itself",
                    resource.name
                )));
            }
            if !names.insert(&resource.name) {
                return Err(Error::Message(format!(
                    "admin resource `{}` is registered twice",
                    resource.name
                )));
            }
            let found_in = |wrong: String| {
                Error::Message(format!("admin resource `{}`: {wrong}", resource.name))
            };
            if self.tenancy.is_some() && resource.repo.custom() {
                return Err(found_in(
                    "custom sources have no tenant data context".into(),
                ));
            }
            if resource.needs_tenant() && self.tenancy.is_none() {
                return Err(found_in("`tenant_rows` needs `Station::tenants`".into()));
            }
            resource.check().map_err(found_in)?;
            if let Some(kind) = &resource.discriminator {
                for other in types.iter().filter(|other| resource.shares_table(other)) {
                    let Some(discriminator) = &other.discriminator else {
                        continue;
                    };
                    if kind.column != discriminator.column {
                        return Err(found_in(format!(
                            "resources on the same table need the same discriminator column as `{}`",
                            other.name,
                        )));
                    }
                    if kind.value == discriminator.value {
                        return Err(found_in(format!(
                            "a discriminator value is already used by `{}`",
                            other.name,
                        )));
                    }
                }
                types.push(resource);
            }
            resource
                .check_csv_import(&self.translations[&self.locales[0]])
                .map_err(found_in)?;
            if resource.comments.is_some() && (self.comments.is_none() || resource.singleton) {
                return Err(found_in(
                    self.translations[&self.locales[0]].t("comments.invalid_resource", &[]),
                ));
            }
            resource
                .check_calendar(&self.translations[&self.locales[0]])
                .map_err(found_in)?;
            resource
                .check_timeline(&self.translations[&self.locales[0]])
                .map_err(found_in)?;
            resource
                .check_kanban(&self.translations[&self.locales[0]])
                .map_err(found_in)?;
            resource
                .check_media(self.roles.is_some(), &self.translations[&self.locales[0]])
                .map_err(found_in)?;
            resource.check_page_controls().map_err(found_in)?;
            self.check_slots(resource).map_err(found_in)?;
            self.check_card_set(&resource.cards, true)
                .map_err(found_in)?;
            self.check_components(resource).map_err(found_in)?;
            self.check_relations(resource).map_err(found_in)?;
        }
        Ok(())
    }

    pub(super) fn check_icons(&self) -> Result<()> {
        let messages = &self.translations[&self.locales[0]];
        let error = |where_found: &str, name: &str| {
            let message = messages.t("icons.unknown_heroicon", &[("name", &format!("{name:?}"))]);
            Error::Message(format!("admin {where_found}: {message}"))
        };
        for resource in &self.resources {
            let mut icons = resource
                .icon
                .as_deref()
                .into_iter()
                .chain(
                    resource
                        .actions
                        .iter()
                        .filter_map(|action| action.icon.as_deref()),
                )
                .chain(
                    resource
                        .filters
                        .iter()
                        .filter_map(|filter| filter.icon.as_deref()),
                )
                .chain(resource.discreet.iter().filter_map(|item| match item {
                    crate::Discreet::Link(link) => link.icon.as_deref(),
                    _ => None,
                }));
            if let Some(name) = icons.find_map(icon::unknown) {
                return Err(error(&format!("resource `{}`", resource.name), name));
            }
        }
        for page in &self.pages {
            if let Some(name) = page.icon.as_deref().and_then(icon::unknown) {
                return Err(error(&format!("page `{}`", page.key), name));
            }
        }
        for dashboard in &self.dashboards {
            if let Some(name) = dashboard.icon.as_deref().and_then(icon::unknown) {
                return Err(error(&format!("dashboard `{}`", dashboard.key), name));
            }
        }
        if let Some(name) = self
            .menu
            .as_ref()
            .or(self.menu_extension.as_ref())
            .into_iter()
            .flat_map(|menu| menu.entries())
            .find_map(|entry| match entry {
                MenuEntry::Section(section) => unknown_section_icon(section),
                MenuEntry::Link(link) => unknown_face_icon(&link.face),
            })
        {
            return Err(error("menu", name));
        }
        for (kind, menu) in [
            ("profile menu", &self.profile_menu),
            ("header menu", &self.header_menu),
        ] {
            if let Some(name) = menu
                .iter()
                .flat_map(|menu| menu.links())
                .find_map(|link| unknown_face_icon(&link.face))
            {
                return Err(error(kind, name));
            }
        }
        Ok(())
    }

    pub(super) fn check_layout(&self) -> Result<()> {
        let messages = &self.translations[&self.locales[0]];
        let sidebar = &self.layout.sidebar;
        if !(sidebar.min_width..=sidebar.max_width).contains(&sidebar.width) {
            let message = messages.t(
                "errors.sidebar_width",
                &[
                    ("min", &sidebar.min_width.to_string()),
                    ("max", &sidebar.max_width.to_string()),
                ],
            );
            return Err(Error::Message(format!(
                "admin station: `sidebar_width`: {message}"
            )));
        }
        if self.layout.back_to_top == Some(0) {
            let message = messages.t("errors.back_to_top", &[]);
            return Err(Error::Message(format!(
                "admin station: `back_to_top`: {message}"
            )));
        }
        Ok(())
    }

    fn check_callouts(&self) -> Result<()> {
        for callout in &self.callouts {
            if let Some(wrong) = callout.wrong(true) {
                return Err(Error::Message(format!("admin station: {wrong}")));
            }
        }
        Ok(())
    }

    fn check_display(&self) -> Result<()> {
        if let Some(name) = &self.timezone {
            if name.parse::<chrono_tz::Tz>().is_err() {
                return Err(Error::Message(format!(
                    "admin station: `timezone` `{name}` isn't a time zone name such as `Asia/Ho_Chi_Minh`"
                )));
            }
        }
        for (what, format) in [
            ("date_format", &self.date_format),
            ("date_time_format", &self.date_time_format),
        ] {
            if let Some(wrong) = format.as_deref().and_then(crate::display::bad_format) {
                return Err(Error::Message(format!("admin station: `{what}`: {wrong}")));
            }
        }
        Ok(())
    }

    fn check_home(&self) -> Result<()> {
        match &self.home {
            Some(name) if !self.resources.iter().any(|r| &r.name == name) => Err(Error::Message(
                format!("admin station: `home` names `{name}`, which is not a resource"),
            )),
            _ => Ok(()),
        }
    }

    fn check_notice_timeout(&self) -> Result<()> {
        match self.notice_timeout {
            Some(timeout) if timeout.is_zero() => Err(Error::Message(
                "admin station: `notice_timeout` must be more than zero".to_string(),
            )),
            _ => Ok(()),
        }
    }

    fn check_cards(&self) -> Result<()> {
        let mut previous = None;
        for (at, label) in &self.card_dividers {
            let wrong = if label.trim().is_empty() {
                "needs a label"
            } else if previous == Some(*at) || *at == self.cards.len() {
                "needs at least one card after it"
            } else {
                previous = Some(*at);
                continue;
            };
            return Err(Error::Message(format!(
                "admin `card_divider` {label:?} {wrong}"
            )));
        }
        Self::check_page_ranges(&self.cards, &self.card_ranges)
            .map_err(|reason| Error::Message(format!("admin `card_ranges`: {reason}")))?;
        self.check_card_set(&self.cards, false)
            .map_err(|reason| Error::Message(format!("admin {reason}")))
    }

    fn check_dashboards(&self) -> Result<()> {
        let mut keys = HashSet::new();
        for board in &self.dashboards {
            let plain = !board.key.is_empty()
                && board
                    .key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if !plain {
                return Err(Error::Message(format!(
                    "dashboard `{}` needs a key of letters, digits, `-` and `_`",
                    board.key
                )));
            }
            if !keys.insert(&board.key) {
                return Err(Error::Message(format!(
                    "dashboard `{}` is added twice",
                    board.key
                )));
            }
            if board.cards.is_empty() {
                return Err(Error::Message(format!(
                    "dashboard `{}` needs a card",
                    board.key
                )));
            }
            let mut previous = None;
            for (at, label) in &board.dividers {
                let wrong = if label.trim().is_empty() {
                    "needs a label"
                } else if previous == Some(*at) || *at == board.cards.len() {
                    "needs at least one card after it"
                } else {
                    previous = Some(*at);
                    continue;
                };
                return Err(Error::Message(format!(
                    "dashboard `{}` divider {label:?} {wrong}",
                    board.key
                )));
            }
            if let Some(controls) = &board.controls {
                controls
                    .check(&self.resources)
                    .and_then(|()| Self::check_reloaded_cards(&board.cards, controls))
                    .map_err(|reason| {
                        Error::Message(format!("dashboard `{}`: {reason}", board.key))
                    })?;
            }
            Self::check_page_ranges(&board.cards, &board.ranges)
                .map_err(|reason| Error::Message(format!("dashboard `{}`: {reason}", board.key)))?;
            self.check_card_set(&board.cards, false)
                .map_err(|reason| Error::Message(format!("dashboard `{}`: {reason}", board.key)))?;
        }
        Ok(())
    }

    fn check_reloaded_cards(
        cards: &[crate::Card],
        controls: &crate::DashboardControls,
    ) -> std::result::Result<(), String> {
        if !controls.reloads() {
            return Ok(());
        }
        for card in cards {
            let key = &card.key;
            if key.is_empty()
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            {
                return Err(format!(
                    "card `{key}` reloads with the controls, so it needs a key of letters, digits, '-' or '_'"
                ));
            }
        }
        Ok(())
    }

    fn check_page_ranges(
        cards: &[crate::Card],
        ranges: &crate::card::Ranges,
    ) -> std::result::Result<(), String> {
        ranges.check()?;
        if ranges.options.is_none() {
            return Ok(());
        }
        let mut followed = false;
        for card in cards.iter().filter(|card| card.loading.follows(ranges)) {
            let key = &card.key;
            if key.is_empty()
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            {
                return Err(format!(
                    "card `{key}` reloads with the range, so it needs a key of letters, digits, '-' or '_'"
                ));
            }
            followed = true;
        }
        if !followed {
            return Err(
                "ranges need a card that reads them, such as a `dashboard_*` or custom card without ranges of its own"
                    .into(),
            );
        }
        Ok(())
    }

    fn check_card_set(
        &self,
        cards: &[crate::Card],
        on_resource: bool,
    ) -> std::result::Result<(), String> {
        let mut keys = HashSet::new();
        for card in cards {
            if !keys.insert(&card.key) {
                return Err(format!("card `{}` is added twice", card.key));
            }
            card.check(&self.resources, on_resource)
                .map_err(|reason| format!("card `{}`: {reason}", card.key))?;
            if card.component.is_some()
                && self.scripts.iter().all(|script| script.trim().is_empty())
            {
                return Err(format!(
                    "card `{}` has nothing to draw it: add a script with `Station::script`",
                    card.key
                ));
            }
        }
        Ok(())
    }

    fn check_slots(&self, resource: &Resource) -> std::result::Result<(), String> {
        let mut seen = HashSet::new();
        for (place, key) in &resource.slots {
            let plain = !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if !plain {
                return Err(format!(
                    "slot `{key}` needs a key of letters, digits, `-` and `_`"
                ));
            }
            if !seen.insert((*place, key.as_str())) {
                return Err(format!("slot `{key}` is added twice"));
            }
            if resource.singleton && place.on_index() {
                return Err(format!(
                    "slot `{key}` is for a list, and this resource is a singleton"
                ));
            }
            if self.scripts.is_empty() {
                return Err(format!(
                    "slot `{key}` has nothing to draw it: add a script with `Station::script`"
                ));
            }
        }
        Ok(())
    }

    fn check_pages(&self) -> Result<()> {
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
                    "has nothing to draw it: add a script with `Station::script`".into(),
                ));
            }
        }
        Ok(())
    }

    fn check_menu(&self) -> Result<()> {
        let resources = self
            .resources
            .iter()
            .map(|resource| resource.name.as_str())
            .collect();
        let pages = self.pages.iter().map(|page| page.key.as_str()).collect();
        let dashboards = self
            .dashboards
            .iter()
            .map(|board| board.key.as_str())
            .collect();
        let mut actions: HashMap<&str, HashSet<&str>> = HashMap::new();
        for resource in &self.resources {
            actions.insert(
                resource.name.as_str(),
                resource
                    .actions
                    .iter()
                    .filter(|action| {
                        action.standalone && !action.follow_up && action.association.is_none()
                    })
                    .map(|action| action.key.as_str())
                    .collect(),
            );
        }
        let mut hotkeys = HashSet::new();
        for resource in &self.resources {
            let error =
                |message| Error::Message(format!("admin resource `{}`: {message}", resource.name));
            if resource
                .color
                .as_deref()
                .is_some_and(|color| !crate::appearance::valid_hex_color(color))
            {
                return Err(error(
                    "color needs a six-digit hex value such as #16a34a".to_owned(),
                ));
            }
            if let Some(keys) = &resource.hotkey {
                if resource.singleton {
                    return Err(error("a resource hotkey needs a list".to_owned()));
                }
                crate::menu::reserve_hotkey(keys, &mut hotkeys).map_err(error)?;
            }
        }
        if let Some(menu) = self.menu.as_ref().or(self.menu_extension.as_ref()) {
            menu.check(&resources, &pages, &dashboards, &actions, &mut hotkeys)
                .map_err(|error| Error::Message(format!("admin station: {error}")))?;
        }
        if let Some(menu) = &self.profile_menu {
            menu.check("profile", &mut hotkeys)
                .map_err(|error| Error::Message(format!("admin station: {error}")))?;
        }
        if let Some(menu) = &self.header_menu {
            menu.check("header", &mut hotkeys)
                .map_err(|error| Error::Message(format!("admin station: {error}")))?;
        }
        self.hotkeys
            .check(&hotkeys)
            .map_err(|error| Error::Message(format!("admin station: {error}")))
    }

    fn check_roles(&self) -> Result<()> {
        match &self.roles {
            Some(roles) => Self::check_table(&crate::resource::ROLE_TABLE, &*roles.repo),
            None => Ok(()),
        }
    }

    /// Impersonation signs a temporary token, so it needs a signing key.
    fn check_obfuscate_ids(&self) -> Result<()> {
        let Some(sqids) = &self.obfuscate_ids else {
            return Ok(());
        };
        sqids
            .check()
            .map_err(|error| Error::Message(format!("admin station: `obfuscate_ids`: {error}")))
    }

    fn check_embed(&self) -> Result<()> {
        if self.embed_ancestors.is_some() && self.embed_route.is_none() {
            return Err(Error::Message(
                "admin station: `embed_ancestors` needs `embed_route`".into(),
            ));
        }
        let Some(path) = &self.embed_route else {
            return Ok(());
        };
        let route = crate::embed::normalize_route(path)
            .map_err(|error| Error::Message(format!("admin station: `embed_route`: {error}")))?;
        if self.resources.iter().any(|resource| resource.name == route) {
            return Err(Error::Message(format!(
                "admin station: `embed_route`: `{path}` is already a resource"
            )));
        }
        if let Some(ancestors) = &self.embed_ancestors {
            if ancestors.is_empty() {
                return Err(Error::Message(
                    "admin station: `embed_ancestors`: name at least one source".into(),
                ));
            }
            if ancestors.iter().any(|source| source == "'none'") && ancestors.len() > 1 {
                return Err(Error::Message(
                    "admin station: `embed_ancestors`: `'none'` stands alone".into(),
                ));
            }
            for source in ancestors {
                if !crate::embed::valid_ancestor(source) {
                    return Err(Error::Message(format!(
                        "admin station: `embed_ancestors`: `{source}` is not `'self'`, `'none'` or an origin"
                    )));
                }
            }
        }
        Ok(())
    }

    fn check_impersonate(&self) -> Result<()> {
        if !self
            .resources
            .iter()
            .any(|resource| resource.impersonate.is_some())
        {
            return Ok(());
        }
        if self
            .signing_key
            .as_deref()
            .is_some_and(|key| !key.trim().is_empty())
        {
            Ok(())
        } else {
            Err(Error::Message(
                "admin station: `impersonate` needs a signing key: call \
                 `Station::signing_key`, or set a Loco JWT signing secret"
                    .into(),
            ))
        }
    }

    fn check_mfa(&self) -> Result<()> {
        match &self.mfa {
            Some(mfa) => Self::check_table(&crate::mfa::TABLE, &**mfa),
            None if self.mfa_required => Err(Error::Message(
                "admin station: `require_mfa` needs `mfa`, the table to keep the secrets in"
                    .to_string(),
            )),
            None => Ok(()),
        }
    }

    /// `lockable` needs the table of locks, and a time that makes sense.
    fn check_edit_locks(&self) -> Result<()> {
        use crate::edit_locks::{LONGEST, SHORTEST};
        for resource in &self.resources {
            let Some(time) = resource.lockable else {
                continue;
            };
            if self.edit_locks.is_none() {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `lockable` needs `Station::locks`",
                    resource.name
                )));
            }
            if !(SHORTEST..=LONGEST).contains(&time) {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `lockable` takes from 10 seconds to a day",
                    resource.name
                )));
            }
        }
        match &self.edit_locks {
            Some(locks) => Self::check_table(&crate::edit_locks::TABLE, &**locks),
            None => Ok(()),
        }
    }

    /// `versions` needs the table of versions, and a count that makes sense.
    fn check_versions(&self) -> Result<()> {
        for resource in &self.resources {
            let Some(most) = resource.versions else {
                continue;
            };
            if self.versions.is_none() {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `versions` needs `Station::versions`",
                    resource.name
                )));
            }
            if !(1..=crate::versions::MOST).contains(&most) {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `versions` keeps from 1 to {} per record",
                    resource.name,
                    crate::versions::MOST
                )));
            }
        }
        match &self.versions {
            Some(versions) => Self::check_table(&crate::versions::TABLE, &**versions),
            None => Ok(()),
        }
    }

    fn check_saved_views(&self) -> Result<()> {
        match &self.saved_views {
            Some(views) => Self::check_table(&crate::views::TABLE, &**views),
            None => Ok(()),
        }
    }

    pub(crate) fn check_webhooks(&self) -> Result<()> {
        if let Some(wrong) = crate::webhooks::wrong(&self.webhooks, self.webhook_retries) {
            return Err(Error::Message(format!("admin station: {wrong}")));
        }
        let Some(deliveries) = &self.webhook_deliveries else {
            for (set, what) in [
                (!self.webhooks.is_empty(), "webhook"),
                (self.declares_webhook_log(), "webhook_log"),
            ] {
                if set {
                    return Err(Error::Message(format!(
                        "admin `{what}` needs `Station::webhook_deliveries`"
                    )));
                }
            }
            return Ok(());
        };
        Self::check_table(&crate::webhooks::TABLE, &**deliveries)
    }

    /// Each composite key is the table's own, and nothing keeps the id of its
    /// records in one column.
    fn check_composite_keys(&self) -> Result<()> {
        let refused = |resource: &Resource, wrong: String| {
            Err(Error::Message(format!(
                "admin resource `{}`: {wrong}",
                resource.name
            )))
        };
        for resource in &self.resources {
            if let Err(wrong) = resource.check_key() {
                return refused(resource, wrong);
            }
        }
        let keyed = |name: &str| {
            relations::find(&self.resources, name).filter(|other| other.declared_key.is_some())
        };
        for resource in &self.resources {
            // An edit of the children inside their parent's form sets the column
            // that says whose they are, which a key can't have set twice.
            for link in &resource.has_many {
                let in_key = keyed(&link.resource).is_some_and(|child| {
                    child
                        .declared_key
                        .iter()
                        .flatten()
                        .any(|column| column == &link.key)
                });
                if link.nested.is_some() && in_key {
                    return refused(
                        resource,
                        format!(
                            "`nested` can't edit `{}`, whose `{}` is part of its composite key; \
                             leave `nested` off and edit them on their own pages",
                            link.resource, link.key
                        ),
                    );
                }
            }
            let actions = resource.actions.iter().flat_map(|action| &action.fields);
            let targets = every_field(&resource.fields)
                .into_iter()
                .map(|(_, field)| field)
                .chain(actions)
                .flat_map(|field| {
                    let any = field.reference.iter().flat_map(|r| &r.targets);
                    let targets = field.target.iter().chain(any);
                    targets.map(move |target| (field, target))
                });
            for (field, target) in targets {
                if keyed(&target.resource).is_some() {
                    return refused(
                        resource,
                        format!(
                            "field `{}` points at `{}`, which has a composite key that no one \
                             column can hold; show the key's columns as ordinary fields, or \
                             give that table an `id` column",
                            field.key, target.resource
                        ),
                    );
                }
            }
        }
        Ok(())
    }

    /// A column that points at a string id has to be able to hold it.
    fn check_string_keys(&self) -> Result<()> {
        for resource in &self.resources {
            for field in &resource.fields {
                if field.kind != Kind::BelongsTo || field.through.is_some() {
                    continue;
                }
                let Some(target) = field
                    .target
                    .as_ref()
                    .and_then(|target| relations::find(&self.resources, &target.resource))
                else {
                    continue;
                };
                let held = resource.repo.id_kind(field.column_name());
                if target.id_kind() == IdKind::Text && held.is_some_and(|held| held != IdKind::Text)
                {
                    return Err(Error::Message(format!(
                        "admin resource `{}`: field `{}` must be a string column to hold the \
                         ids of `{}`",
                        resource.name, field.key, target.name
                    )));
                }
            }
        }
        Ok(())
    }

    /// The recent-actions card needs history, and a UUID or string id needs room
    /// in it.
    fn check_history(&self) -> Result<()> {
        if self.history.is_none() {
            for (set, what) in [
                (self.declares_audit_log(), "audit_log"),
                (self.keep_deleted_values, "keep_deleted_values"),
            ] {
                if set {
                    return Err(Error::Message(format!(
                        "admin `{what}` needs `Station::history`"
                    )));
                }
            }
        }
        let Some(history) = &self.history else {
            if self
                .cards
                .iter()
                .any(|card| matches!(card.source, crate::card::Source::RecentActions))
            {
                return Err(Error::Message(
                    "admin card `recent_actions` needs `Station::history`".into(),
                ));
            }
            return Ok(());
        };
        Self::check_table(&history::TABLE, &**history)?;
        let worded = self.resources.iter().find(|r| r.id_kind() != IdKind::Int);
        if let Some(resource) = worded.filter(|_| !history.is_text("subject_id")) {
            return Err(Error::Message(format!(
                "admin history: `subject_id` must be a string column to hold the UUIDs or \
                 string ids of `{}`",
                resource.name
            )));
        }
        Ok(())
    }

    fn check_table(spec: &crate::repo::TableSpec, table: &dyn crate::repo::Repo) -> Result<()> {
        spec.check(table).map_err(Error::Message)
    }

    /// A field that names a component has a script to draw it.
    fn check_components(&self, resource: &Resource) -> Result<(), String> {
        let actions = resource.actions.iter().flat_map(|a| &a.fields);
        for field in resource.fields.iter().chain(actions) {
            self.check_field_component(field)?;
        }
        let mut offered = HashSet::new();
        for key in &resource.view_types {
            if !offered.insert(key) {
                return Err(format!("view type `{key}` is enabled twice"));
            }
            if key != "split" && !self.view_types.iter().any(|(name, _)| name == key) {
                return Err(format!(
                    "view type `{key}` is not registered with Station::view_type"
                ));
            }
            if resource.singleton {
                return Err("a singleton has no alternative list layout".into());
            }
        }
        if let Some(key) = &resource.default_view_type {
            let offered = offered.contains(key) || (key == "tree" && resource.tree.is_some());
            if !offered || resource.default_grid || resource.default_map {
                return Err(format!(
                    "default view type `{key}` needs an enabled view and must be the only default"
                ));
            }
        }
        Ok(())
    }

    fn check_field_component(&self, field: &crate::Field) -> Result<(), String> {
        if let Some(name) = &field.component {
            let registered = self
                .plugins
                .fields
                .iter()
                .any(|renderer| &renderer.key == name);
            if !registered && field.registered_component {
                let messages = &self.translations[&self.locales[0]];
                return Err(messages.t(
                    "plugins.missing_field",
                    &[("field", &field.key), ("name", name)],
                ));
            }
            if !registered && self.scripts.is_empty() {
                return Err(format!(
                    "field `{}` names a component, but no script is \
                     added with `Station::script`",
                    field.key
                ));
            }
        }
        for child in field.look.list.fields.iter().chain(&field.pivot_fields) {
            self.check_field_component(child)?;
        }
        Ok(())
    }

    pub(super) fn check_view_types(&self) -> Result<()> {
        if self.scripts.is_empty()
            && self.view_types.iter().any(|(key, _)| {
                !self
                    .plugins
                    .views
                    .iter()
                    .any(|renderer| &renderer.key == key)
            })
        {
            return Err(Error::Message("admin view types require a script".into()));
        }
        let mut declared = HashSet::new();
        for (key, label) in &self.view_types {
            let valid = crate::extension::plugin::valid_key(key)
                && !matches!(key.as_str(), "table" | "grid" | "map");
            if !valid || label.trim().is_empty() || !declared.insert(key) {
                return Err(Error::Message(format!(
                    "admin view type `{key}`: expected a unique custom key and a label"
                )));
            }
        }
        Ok(())
    }

    /// What a field or a `has_many` points at is there, and points back.
    fn check_relations(&self, resource: &Resource) -> Result<(), String> {
        resource.check_reference_targets(&self.resources)?;
        if let Some(nested) = &resource.nested_in {
            let parent = relations::find(&self.resources, &nested.resource);
            let valid = !resource.singleton
                && !resource.repo.custom()
                && !resource.saves_itself()
                && nested.resource != resource.name
                && parent.is_some_and(|parent| {
                    !parent.singleton
                        && parent
                            .has_many
                            .iter()
                            .any(|link| link.resource == resource.name && link.key == nested.key)
                })
                && resource.fields.iter().any(|field| {
                    field.key == nested.key
                        && field.kind == Kind::BelongsTo
                        && field.show_when.is_none()
                        && field
                            .target
                            .as_ref()
                            .is_some_and(|target| target.resource == nested.resource)
                });
            if !valid {
                return Err(format!(
                    "nested_in needs a stored belongs_to with a matching has_many for `{}.{}` on a different database resource",
                    nested.resource, nested.key
                ));
            }
        }
        for action in &resource.actions {
            if let Some((parent, key)) = &action.association {
                let declared = relations::find(&self.resources, parent).is_some_and(|parent| {
                    parent
                        .has_many
                        .iter()
                        .any(|link| link.resource == resource.name && &link.key == key)
                });
                if !declared || action.view == Some(crate::View::Show) {
                    return Err(format!("action `{}`: in_association needs a declared has_many list `{parent}.{key}`", action.key));
                }
            }
            for field in &action.fields {
                if let Some(target) = &field.target {
                    let usable =
                        relations::find(&self.resources, &target.resource).is_some_and(|other| {
                            other.repo.nullable(&target.display).is_some()
                                && !other.fields.iter().any(|candidate| {
                                    candidate.key == target.display
                                        && (matches!(candidate.kind, Kind::Hidden | Kind::Password)
                                            || candidate.show_when.is_some())
                                })
                                && !(other.repo.custom() && field.choices.is_some())
                        });
                    if !usable {
                        return Err(format!("action `{}`: field `{}` needs a readable target resource and display column", action.key, field.key));
                    }
                }
            }
        }
        if resource.misplaced_nested {
            return Err("nested must follow a has_many that has no nested declaration".into());
        }
        if resource.misplaced_link_hooks {
            return Err("link callbacks must follow a has_many_attachable declaration".into());
        }
        if resource.misplaced_association {
            return Err("authorize_association must follow a has_many or has_one".into());
        }
        for field in resource.fields.iter().filter(|field| field.can_create) {
            let usable = field.kind == Kind::BelongsTo
                && field.writable()
                && field
                    .target
                    .as_ref()
                    .and_then(|target| relations::find(&self.resources, &target.resource))
                    .is_some_and(|target| !target.singleton);
            if !usable {
                return Err(format!("field `{}`: can_create needs an editable belongs_to targeting a resource with a New form", field.key));
            }
        }
        let targets = every_field(&resource.fields)
            .into_iter()
            .filter_map(|(_, f)| f.target.as_ref());
        for target in targets {
            if relations::find(&self.resources, &target.resource).is_some_and(|r| r.repo.custom()) {
                return Err(format!(
                    "custom resource `{}` cannot be a database association target",
                    target.resource
                ));
            }
            let found = self
                .resources
                .iter()
                .any(|r| r.name == target.resource && r.repo.nullable(&target.display).is_some());
            if !found {
                return Err(format!(
                    "no resource `{}` with column `{}`",
                    target.resource, target.display
                ));
            }
        }
        for field in resource
            .fields
            .iter()
            .filter(|field| field.kind == Kind::BelongsTo && field.searchable)
        {
            let Some(target) = &field.target else {
                continue;
            };
            let Some(linked) = relations::find(&self.resources, &target.resource) else {
                continue;
            };
            let private = linked.fields.iter().any(|other| {
                other.key == target.display && matches!(other.kind, Kind::Password | Kind::Hidden)
            });
            if private || !linked.repo.is_text(&target.display) {
                return Err(format!(
                    "field `{}`: searching a belongs_to follows a text display column",
                    field.key
                ));
            }
        }
        for field in &resource.fields {
            if field.association_table {
                let compatible = field
                    .link
                    .as_ref()
                    .zip(field.pivot_resource(resource))
                    .zip(
                        field
                            .target
                            .as_ref()
                            .and_then(|target| relations::find(&self.resources, &target.resource)),
                    )
                    .is_some_and(|((link, pivot), target)| {
                        let (owner_key, other_key) = link.0.keys();
                        [(owner_key, resource), (other_key, target)]
                            .into_iter()
                            .all(|(key, parent)| match parent.id_kind() {
                                IdKind::Int => pivot.repo.integer_range(key).is_some(),
                                kind => pivot.repo.id_kind(key) == Some(kind),
                            })
                    });
                if !compatible {
                    return Err(format!(
                        "association table `{}` needs join keys matching the resource ID types",
                        field.key
                    ));
                }
            }
            if matches!(
                field.field_order,
                Some(crate::resource::FieldOrder::Display)
            ) {
                if let Some(target) = &field.target {
                    let linked = relations::find(&self.resources, &target.resource);
                    if linked.is_some_and(|other| {
                        other.fields.iter().any(|f| {
                            f.key == target.display
                                && matches!(f.kind, Kind::Password | Kind::Hidden)
                        })
                    }) {
                        return Err(format!(
                            "field `{}`: cannot sort by a private display column",
                            field.key
                        ));
                    }
                }
            }
            let Some(through) = &field.through else {
                continue;
            };
            let wrong = |why: String| Err(format!("`{}` {why}", field.key));
            let followed = resource
                .fields
                .iter()
                .find(|f| f.key == through.key && f.kind == Kind::BelongsTo);
            let Some(target) = followed.and_then(|f| f.target.as_ref()) else {
                return wrong(format!(
                    "goes through `{}`, which isn't a `belongs_to` field of this resource",
                    through.key
                ));
            };
            let linked = relations::find(&self.resources, &target.resource);
            if !linked.is_some_and(|l| l.fields.iter().any(|f| f.key == through.column)) {
                return wrong(format!(
                    "needs resource `{}` to declare a field `{}`",
                    target.resource, through.column
                ));
            }
            if resource.repo.nullable(&field.key).is_some() {
                return wrong(
                    "has the name of a column of this table, which it would hide".to_string(),
                );
            }
            if field.target.is_some()
                || field.link.is_some()
                || field.compute.is_some()
                || field.tally.is_some()
                || field.holds_files()
            {
                return wrong(
                    "must be an ordinary kind, not one that links or computes".to_string(),
                );
            }
            if field.inline_editable {
                return wrong(
                    "can't be edited in the list: change it on the record's page".to_string(),
                );
            }
            // Ordering, searching, filtering and saving need a column of the
            // other table, not something the other resource works out.
            let plain = linked.is_some_and(|l| {
                l.fields
                    .iter()
                    .find(|f| f.key == through.column)
                    .is_some_and(|f| f.stored() && f.through.is_none())
            });
            let asks = field.sortable
                || field.searchable
                || field.filterable
                || field.searchable_individually;
            if asks && !plain {
                return wrong(format!(
                    "can't be sorted, searched or filtered: `{}` isn't a column of the table \
                     of `{}`",
                    through.column, target.resource
                ));
            }
            if let Some(linked) = linked.filter(|_| !field.readonly) {
                // An edit changes two records at once, in one transaction.
                if resource.saves_itself() || linked.saves_itself() {
                    return wrong(format!(
                        "can't be edited here: `{}` or `{}` is saved by `save_with`, \
                         which can't share a transaction; make it `readonly`",
                        resource.name, linked.name
                    ));
                }
                if !plain {
                    return wrong(format!(
                        "can't be edited here: `{}` of `{}` isn't a column of its own \
                         table; make it `readonly`",
                        through.column, linked.name
                    ));
                }
            }
        }
        for field in &resource.fields {
            let Some(tally) = &field.tally else {
                continue;
            };
            let wrong = |why: String| Err(format!("`{}` {why}", field.key));
            let child = relations::find(&self.resources, &tally.resource);
            let Some(child) = child.filter(|child| {
                child.fields.iter().any(|f| {
                    f.key == tally.key
                        && f.kind == Kind::BelongsTo
                        && relations::points_at(&self.resources, f, resource)
                })
            }) else {
                return wrong(format!(
                    "needs resource `{}` with a `belongs_to` field `{}` pointing back",
                    tally.resource, tally.key
                ));
            };
            if let Some(column) = &tally.sum {
                if child.repo.integer_range(column).is_none() && !child.repo.is_float(column) {
                    return wrong(format!(
                        "can't add up `{column}`, it needs an integer or float column"
                    ));
                }
            }
            if field.searchable {
                return wrong("can't be searched".to_string());
            }
            // Its subquery couldn't tell its own rows from those outside.
            if field.sortable && child.repo.table() == resource.repo.table() {
                return wrong("counts its own table, which can't be sorted by yet".to_string());
            }
        }
        let mut associations = HashSet::new();
        for (many, singular) in resource
            .has_many
            .iter()
            .map(|many| (many, false))
            .chain(resource.has_one.iter().map(|one| (one, true)))
        {
            if many.hooks.configured() && !many.attachable {
                return Err("link callbacks need a has_many_attachable association".into());
            }
            if !associations.insert((&many.resource, &many.key)) {
                return Err(format!(
                    "association `{}.{}` is registered twice",
                    many.resource, many.key
                ));
            }
            let matched = relations::find(&self.resources, &many.resource).is_some_and(|r| {
                r.fields.iter().any(|f| {
                    f.key == many.key
                        && f.kind == Kind::BelongsTo
                        && relations::points_at(&self.resources, f, resource)
                        && (!singular
                            || (!r.singleton
                                && f.constraints
                                    .unique
                                    .as_ref()
                                    .is_some_and(|unique| unique.within.is_none())))
                })
            });
            if !matched {
                return Err(format!(
                    "`{}` needs resource `{}` with a {}`belongs_to` field `{}` pointing back",
                    if singular { "has_one" } else { "has_many" },
                    many.resource,
                    if singular { "unique " } else { "" },
                    many.key
                ));
            }
            if many.attachable
                && !relations::find(&self.resources, &many.resource).is_some_and(|child| {
                    !child.saves_itself()
                        && child.repo.nullable(&many.key) == Some(true)
                        && child.fields.iter().any(|field| {
                            field.key == many.key
                                && field.writable()
                                && field.stored()
                                && !field.required
                                && !field.lock_on_edit
                        })
                })
            {
                return Err(format!(
                    "attachable has_many needs an editable, optional foreign key `{}.{}` and a child using the standard save",
                    many.resource, many.key
                ));
            }
            if let Some(nested) = many.nested {
                let child = relations::find(&self.resources, &many.resource)
                    .ok_or_else(|| format!("no nested resource `{}`", many.resource))?;
                let local = |resource: &Resource| {
                    !resource.saves_itself()
                        && resource
                            .fields
                            .iter()
                            .all(|field| field.through.is_none() || !field.writable())
                };
                let backlink = child.fields.iter().find(|field| field.key == many.key);
                if !(1..=100).contains(&nested.limit) {
                    return Err("nested limit must be between 1 and 100".into());
                }
                if !local(resource) || !local(child) || child.destroys_itself() || child.singleton {
                    return Err("nested requires a child collection and standard transactional saves and deletes".into());
                }
                if !backlink.is_some_and(|field| {
                    field.stored()
                        && field.writable()
                        && field
                            .target
                            .as_ref()
                            .is_some_and(|target| target.resource == resource.name)
                        && field.choices.is_none()
                        && field.depends_on.is_empty()
                        && !field.has_condition()
                }) || child
                    .fields
                    .iter()
                    .any(|field| field.depends_on.contains(&many.key))
                {
                    return Err(format!("nested needs a plain editable belongs_to `{}.{}` pointing to this resource", many.resource, many.key));
                }
            }
        }
        Ok(())
    }
}

fn unknown_section_icon(section: &Section) -> Option<&str> {
    section
        .icon
        .as_deref()
        .and_then(icon::unknown)
        .or_else(|| section.items.iter().find_map(unknown_item_icon))
}

fn unknown_item_icon(item: &Item) -> Option<&str> {
    match item {
        Item::Group(section) => unknown_section_icon(section),
        _ => item.face().and_then(unknown_face_icon),
    }
}

fn unknown_face_icon(face: &Face) -> Option<&str> {
    face.icon
        .as_deref()
        .and_then(icon::unknown)
        .or_else(|| face.children.iter().find_map(unknown_item_icon))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// Every `bad_*` check is called from somewhere: a check nobody calls
    /// refuses nothing, and the declaration it was written for boots anyway.
    #[test]
    fn every_bad_check_is_called() {
        fn sources(dir: &Path, into: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    sources(&path, into);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    into.push(std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let mut files = Vec::new();
        sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        let code = files.join("\n");
        let mut names: Vec<&str> = code
            .match_indices("fn bad_")
            .map(|(at, _)| {
                let rest = &code[at + 3..];
                let end = rest
                    .find(|c: char| !(c.is_ascii_lowercase() || c == '_'))
                    .unwrap();
                &rest[..end]
            })
            .filter(|name| name.len() > "bad_".len())
            .collect();
        names.sort_unstable();
        names.dedup();
        assert!(names.len() > 15, "found only {names:?}");
        for name in names {
            let calls = code.matches(&format!("{name}(")).count();
            assert!(calls > 1, "`{name}` is declared but never called");
        }
    }
}
