use crate::display::Display;
use std::{
    collections::{HashMap, HashSet},
    future::Future,
    path::PathBuf,
    pin::Pin,
    str::FromStr,
    sync::Arc,
    time::{Duration, SystemTime},
};

use crate::kernel::error::{Error, Result};
use crate::resource::{Pagination, MAX_PER_PAGE};
use crate::Context;
use sea_orm::{ActiveModelBehavior, ActiveModelTrait, EntityTrait, IntoActiveModel, TryIntoModel};
use serde::{de::DeserializeOwned, Serialize};

use crate::{
    history, i18n,
    repo::{Repo, SeaRepo},
    resource::repeater::{every_field, split_address},
    Card, Dashboard, Menu, MenuBar, Page, Resource, RowControls,
};

type Authorize =
    Box<dyn Fn(Context, String) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync>;

pub const DEFAULT_PATH: &str = "/admin";

mod cluster;
mod declarations;

/// Names that would take another address under the panel.
const RESERVED: [&str; 4] = ["api", "static", "pictures", "_clusters"];

/// Validate a normalized mount prefix. The empty prefix puts the panel at root.
pub fn valid_base(base: &str) -> bool {
    base.is_empty()
        || base.strip_prefix('/').is_some_and(|path| {
            path.split('/').all(|part| {
                !matches!(part, "" | "." | "..")
                    && part
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte))
            })
        })
}

/// Vertical spacing of record rows.
#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Tight,
    #[default]
    Normal,
    Relaxed,
}

impl std::str::FromStr for Density {
    type Err = String;

    fn from_str(name: &str) -> std::result::Result<Self, Self::Err> {
        match name {
            "tight" => Ok(Self::Tight),
            "normal" => Ok(Self::Normal),
            "relaxed" => Ok(Self::Relaxed),
            _ => Err(format!("expected tight, normal or relaxed, got {name:?}")),
        }
    }
}

impl TryFrom<&str> for Density {
    type Error = String;

    fn try_from(name: &str) -> std::result::Result<Self, Self::Error> {
        name.parse()
    }
}

pub struct ActiveAdmin {
    pub title: String,
    pub context_factory: Result<Option<crate::kernel::context::ContextFactory>, &'static str>,
    path: String,
    pub hotkeys: crate::Hotkeys,
    pub appearance: crate::Appearance,
    pub layout: crate::layout::PanelLayout,
    pub editor: Option<crate::Editor>,
    pub click_row_to_view: bool,
    /// Offered languages; the first is the default.
    pub locales: Vec<String>,
    pub translations: HashMap<String, Arc<i18n::Messages>>,
    /// Set by [`ActiveAdmin::translations`].
    added_translations: Vec<i18n::Translation>,
    /// Set by [`ActiveAdmin::locales_path`].
    locales_path: PathBuf,
    pub resources: Vec<Resource>,
    pub notifications: Option<crate::Notifications>,
    pub assistant: Option<crate::Assistant>,
    pub rest_api: Option<crate::RestApi>,
    pub tenancy: Option<crate::tenant::Tenancy>,
    pub row_controls: RowControls,
    /// Set by [`ActiveAdmin::per_page`].
    per_page: Option<u64>,
    /// Set by [`ActiveAdmin::per_page_steps`].
    per_page_steps: Option<Vec<u64>>,
    density: std::result::Result<Density, String>,
    pub cards: Vec<Card>,
    /// Each label and the index of the first card in its group.
    pub card_dividers: Vec<(usize, String)>,
    /// Set by [`ActiveAdmin::card_ranges`].
    pub card_ranges: crate::card::Ranges,
    /// Set by [`ActiveAdmin::dashboard`].
    pub dashboards: Vec<Dashboard>,
    pub pages: Vec<Page>,
    pub clusters: Vec<cluster::Cluster>,
    /// Set by [`ActiveAdmin::menu`]. Absent, the menu is built from each resource.
    pub menu: Option<Menu>,
    pub menu_extension: Option<Menu>,
    /// Set by [`ActiveAdmin::profile_menu`].
    pub profile_menu: Option<MenuBar>,
    /// Set by [`ActiveAdmin::header_menu`].
    pub header_menu: Option<MenuBar>,
    pub breadcrumbs: Option<Vec<crate::Breadcrumb>>,
    /// The app's own JavaScript.
    pub scripts: Vec<String>,
    pub plugins: crate::extension::plugin::Plugins,
    pub view_types: Vec<(String, String)>,
    pub style: Option<String>,
    /// Set by [`ActiveAdmin::csp`].
    pub csp: Option<crate::Csp>,
    /// The table of who changed what.
    pub history: Option<Arc<dyn Repo>>,
    pub comments: Option<Arc<dyn Repo>>,
    pub direct_uploads: crate::direct_uploads::Grants,
    /// Set by [`ActiveAdmin::open_by_default`].
    pub open_by_default: bool,
    /// The resources nothing says who may use. Filled in by `mount`.
    pub unruled: Vec<String>,
    /// Set by [`ActiveAdmin::stacked_fields`].
    stacked_fields: bool,
    /// Set by [`ActiveAdmin::audit_log`].
    audit_log: Option<Authorize>,
    pub webhooks: Vec<crate::webhooks::Webhook>,
    pub webhook_deliveries: Option<Arc<dyn Repo>>,
    /// Set by [`ActiveAdmin::webhook_log`].
    webhook_log: Option<Authorize>,
    pub webhook_retries: crate::webhooks::Retries,
    /// Set by `ActiveAdmin::mount`, which has what it takes to send them.
    pub webhook_sender: Option<Arc<dyn crate::webhooks::Sender>>,
    /// Set by [`ActiveAdmin::keep_deleted_values`].
    pub keep_deleted_values: bool,
    /// Set by [`ActiveAdmin::realtime`].
    pub realtime: Option<crate::Realtime>,
    /// The table of lists saved under a name.
    pub saved_views: Option<Arc<dyn Repo>>,
    /// The table of who is editing which record.
    pub edit_locks: Option<Arc<dyn Repo>>,
    /// The table of what records held after each save.
    pub versions: Option<Arc<dyn Repo>>,
    /// Set by [`ActiveAdmin::roles`].
    pub roles: Option<Arc<crate::resource::Roles>>,
    /// Set by [`ActiveAdmin::mfa`]: the table of second steps.
    pub mfa: Option<Arc<dyn Repo>>,
    /// Set by [`ActiveAdmin::require_mfa`].
    pub mfa_required: bool,
    /// Set by [`ActiveAdmin::callout`].
    pub callouts: Vec<crate::callout::Callout>,
    /// Set by [`ActiveAdmin::timezone`], [`ActiveAdmin::date_format`] and [`ActiveAdmin::date_time_format`].
    pub timezone: Option<String>,
    pub date_format: Option<String>,
    pub date_time_format: Option<String>,
    /// Set by [`ActiveAdmin::home`].
    pub home: Option<String>,
    /// Set by [`ActiveAdmin::notice_timeout`].
    pub notice_timeout: Option<Duration>,
    pub user_name: Option<history::UserName>,
    pub user_profile: Option<crate::profile::ProfileLookup>,
    pub staff_role: Option<crate::profile::StaffLookup>,
    pub authorize: Authorize,
    pub authenticate: Option<crate::authentication::Authenticate>,
    pub auth_paths: Option<crate::authentication::AuthPaths>,
    pub bearer: Option<crate::authentication::Bearer>,
    pub signing_key: Option<String>,
    status_page: Option<Authorize>,
    /// Set by [`ActiveAdmin::developer_tools`].
    developer_tools: Option<Authorize>,
    /// Set by [`ActiveAdmin::field_defaults`].
    field_defaults: Option<FieldDefaults>,
    /// Set by [`ActiveAdmin::obfuscate_ids`].
    pub obfuscate_ids: Option<crate::Sqids>,
    /// Set by [`ActiveAdmin::embed_route`], without a leading slash.
    pub embed_route: Option<String>,
    /// Set by [`ActiveAdmin::embed_ancestors`]. Absent, embed pages allow `'self'`.
    pub embed_ancestors: Option<Vec<String>>,
}

type FieldDefaults = Box<dyn Fn(crate::Kind, crate::Field) -> crate::Field + Send + Sync>;

/// A panel that has passed every check, with what the routes need.
pub struct Prepared {
    pub active_admin: ActiveAdmin,
    pub density: Density,
    pub editor_links: HashMap<String, String>,
}

impl ActiveAdmin {
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            context_factory: Ok(None),
            path: DEFAULT_PATH.to_string(),
            hotkeys: crate::Hotkeys::default(),
            appearance: crate::Appearance::light(),
            layout: crate::layout::PanelLayout::default(),
            editor: None,
            click_row_to_view: false,
            locales: vec!["en".to_string()],
            translations: HashMap::new(),
            added_translations: Vec::new(),
            locales_path: "config/locales".into(),
            resources: Vec::new(),
            notifications: None,
            assistant: None,
            rest_api: None,
            tenancy: None,
            row_controls: RowControls::default(),
            per_page: None,
            per_page_steps: None,
            density: Ok(Density::default()),
            cards: Vec::new(),
            card_dividers: Vec::new(),
            card_ranges: Default::default(),
            dashboards: Vec::new(),
            pages: Vec::new(),
            clusters: Vec::new(),
            menu: None,
            menu_extension: None,
            profile_menu: None,
            header_menu: None,
            breadcrumbs: None,
            scripts: Vec::new(),
            plugins: crate::extension::plugin::Plugins::default(),
            view_types: Vec::new(),
            style: None,
            csp: None,
            history: None,
            comments: None,
            direct_uploads: Default::default(),
            audit_log: None,
            webhooks: Vec::new(),
            webhook_deliveries: None,
            webhook_log: None,
            webhook_retries: Default::default(),
            webhook_sender: None,
            open_by_default: false,
            unruled: Vec::new(),
            stacked_fields: false,
            keep_deleted_values: false,
            realtime: None,
            saved_views: None,
            edit_locks: None,
            versions: None,
            roles: None,
            mfa: None,
            mfa_required: false,
            callouts: Vec::new(),
            timezone: None,
            date_format: None,
            date_time_format: None,
            home: None,
            notice_timeout: None,
            user_name: None,
            user_profile: None,
            staff_role: None,
            authorize: Box::new(|_, _| Box::pin(async { false })),
            authenticate: None,
            auth_paths: None,
            bearer: None,
            signing_key: None,
            status_page: None,
            developer_tools: None,
            field_defaults: None,
            obfuscate_ids: None,
            embed_route: None,
            embed_ancestors: None,
        }
    }

    /// Write record ids in URLs and JSON as sqids, so they don't count up.
    ///
    /// ```ignore
    /// ActiveAdmin::new("App").obfuscate_ids(Sqids::default())
    /// ```
    ///
    /// UUID ids are left as they are. A bad alphabet is refused at `mount`.
    #[must_use]
    pub fn obfuscate_ids(mut self, sqids: crate::Sqids) -> Self {
        self.obfuscate_ids = Some(sqids);
        self
    }

    /// Serve the panel's resource pages under `path` without the sidebar and
    /// header, so the host app can put a list in an iframe.
    ///
    /// ```ignore
    /// ActiveAdmin::new("App").embed_route("/embed") // GET /admin/embed/products
    /// ```
    ///
    /// Sign-in, `authorize`, `rows` and history still apply. The rest of the
    /// panel stays unframeable. A bad path is refused at `mount`.
    #[must_use]
    pub fn embed_route(mut self, path: &str) -> Self {
        self.embed_route = Some(path.to_string());
        self
    }

    /// Who may frame the embed pages, as `frame-ancestors` sources such as
    /// `'self'` or `https://shop.example`. The default is `'self'`. Needs
    /// [`ActiveAdmin::embed_route`]. `mount` refuses `*`, several sources in one
    /// string, and anything that isn't an origin.
    #[must_use]
    pub fn embed_ancestors(mut self, ancestors: &[&str]) -> Self {
        self.embed_ancestors = Some(
            ancestors
                .iter()
                .map(|source| (*source).to_string())
                .collect(),
        );
        self
    }

    /// `frame-ancestors` for an embed page.
    pub fn embed_ancestors_value(&self) -> String {
        self.embed_ancestors
            .as_ref()
            .filter(|list| !list.is_empty())
            .map(|list| list.join(" "))
            .unwrap_or_else(|| "'self'".into())
    }

    /// Whether this address is an embed page of the panel.
    pub fn is_embed_path(&self, uri_path: &str) -> bool {
        self.embed_route
            .as_deref()
            .is_some_and(|route| crate::embed::is_embed_path(self.base(), route, uri_path))
    }

    /// Settings every field of a kind starts with, so they needn't be repeated.
    /// The closure gets each field and its kind and returns the field to use.
    /// A field that opts out with [`crate::Field::no_defaults`] is left alone.
    /// Defaults are checked like any other declaration: `mount` refuses one
    /// that doesn't suit a field it reaches, so match on the kind.
    ///
    /// ```ignore
    /// ActiveAdmin::new("App").field_defaults(|kind, f| match kind {
    ///     Kind::Datetime => f.sortable(),
    ///     _ => f,
    /// })
    /// ```
    #[must_use]
    pub fn field_defaults(
        mut self,
        defaults: impl Fn(crate::Kind, crate::Field) -> crate::Field + Send + Sync + 'static,
    ) -> Self {
        self.field_defaults = Some(Box::new(defaults));
        self
    }

    /// Open a record when someone clicks a noninteractive part of its list
    /// row or mobile card. Other controls in the row keep their own actions.
    #[must_use]
    pub fn click_row_to_view(mut self, enabled: bool) -> Self {
        self.click_row_to_view = enabled;
        self
    }

    /// Show the panel in one language: `en` (default) or `vi`.
    #[must_use]
    pub fn locale(self, locale: &str) -> Self {
        self.locales(&[locale])
    }

    /// Offer several languages; the first is the default.
    ///
    /// Each request uses the language chosen with the switcher or `?locale=`,
    /// else the browser's `Accept-Language`, else the default.
    ///
    /// `config/locales/{locale}.yml` in your app overrides messages, adds a
    /// language, and translates resource and field labels.
    ///
    /// An empty list keeps the current setting.
    #[must_use]
    pub fn locales(mut self, locales: &[&str]) -> Self {
        if !locales.is_empty() {
            self.locales = locales.iter().map(ToString::to_string).collect();
        }
        self
    }

    /// Add text in code, in the form of a file in `config/locales`. A plugin
    /// ships its words this way, and an app can keep its own in the binary.
    ///
    /// ```ignore
    /// .translations("vi", include_str!("../locales/vi.yml"))
    /// ```
    ///
    /// Later ones win over earlier ones, the app's over a plugin's whatever
    /// the order, and the files in [`locales_path`](ActiveAdmin::locales_path)
    /// over them all. A language the panel doesn't offer is ignored.
    #[must_use]
    pub fn translations(mut self, locale: &str, yaml: &str) -> Self {
        self.added_translations.push(i18n::Translation {
            locale: locale.to_string(),
            yaml: yaml.to_string(),
            by_plugin: self.plugins.registering(),
        });
        self
    }

    /// Read the app's translations from this folder instead of
    /// `config/locales`. A relative path starts at the working directory.
    #[must_use]
    pub fn locales_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.locales_path = path.into();
        self
    }

    /// Set the default row control layout for resource and related tables.
    /// [`Resource::row_controls`] overrides it.
    #[must_use]
    pub fn row_controls(mut self, controls: RowControls) -> Self {
        self.row_controls = controls;
        self
    }

    /// Rows on a page of every list, from 1 to 100; 20 otherwise.
    /// [`Resource::per_page`] overrides it.
    #[must_use]
    pub fn per_page(mut self, rows: u64) -> Self {
        self.per_page = Some(rows);
        self
    }

    /// The page sizes users can switch between, each from 1 to 100, in place
    /// of 20, 50 and 100. A list's own size is offered besides.
    ///
    /// ```ignore
    /// ActiveAdmin::new("Shop").per_page(25).per_page_steps(&[10, 25, 50, 100])
    /// ```
    #[must_use]
    pub fn per_page_steps(mut self, steps: &[u64]) -> Self {
        self.per_page_steps = Some(steps.to_vec());
        self
    }

    /// Set row spacing on resource tables, including related lists, and on
    /// dashboard table and list cards. The default is [`Density::Normal`].
    /// Use a [`Density`] or a name ("tight", "normal", "relaxed") from app
    /// configuration. An unknown name makes `ActiveAdmin::mount` fail.
    #[must_use]
    pub fn density<D: TryInto<Density>>(mut self, density: D) -> Self
    where
        D::Error: std::fmt::Display,
    {
        self.density = density.try_into().map_err(|error| error.to_string());
        self
    }

    /// Box a message above every page of the panel.
    ///
    /// ```ignore
    /// ActiveAdmin::new("Shop").callout(Callout::info("Maintenance on Sunday").dismissible())
    /// ```
    #[must_use]
    pub fn callout(mut self, callout: crate::callout::Callout) -> Self {
        self.callouts.push(callout);
        self
    }

    /// Show and export times in this time zone (an IANA name such as
    /// `Asia/Ho_Chi_Minh`), whatever the browser's. Times stay UTC in the
    /// database, and what is typed is read in this zone too.
    ///
    /// ```ignore
    /// ActiveAdmin::new("Shop").timezone("Asia/Ho_Chi_Minh")
    /// ```
    #[must_use]
    pub fn timezone(mut self, name: &str) -> Self {
        self.timezone = Some(name.to_string());
        self
    }

    /// Write dates, on the screen and in the CSV, with these letters: `%Y %y %m
    /// %d %e %H %M %S`, and `%%`.
    ///
    /// ```ignore
    /// ActiveAdmin::new("Shop").date_format("%d/%m/%Y")
    /// ```
    #[must_use]
    pub fn date_format(mut self, format: &str) -> Self {
        self.date_format = Some(format.to_string());
        self
    }

    /// Write dates with times, as [`ActiveAdmin::date_format`] writes dates.
    ///
    /// ```ignore
    /// ActiveAdmin::new("Shop").date_time_format("%d/%m/%Y %H:%M")
    /// ```
    #[must_use]
    pub fn date_time_format(mut self, format: &str) -> Self {
        self.date_time_format = Some(format.to_string());
        self
    }

    /// Open this resource, rather than the dashboard, at `/admin`. It is
    /// named as it was given to [`Resource::new`].
    ///
    /// ```ignore
    /// ActiveAdmin::new("Shop").home("orders")
    /// ```
    #[must_use]
    pub fn home(mut self, resource: &str) -> Self {
        self.home = Some(resource.to_string());
        self
    }

    /// How dates and times are written, as set.
    pub fn display(&self) -> Display {
        Display {
            timezone: self.timezone.as_deref().and_then(|name| name.parse().ok()),
            date: self.date_format.clone(),
            date_time: self.date_time_format.clone(),
        }
    }

    /// Hide what an action reported ("Saved") after this long. Without it a
    /// notice stays until the user leaves the page. It must be more than zero.
    ///
    /// ```ignore
    /// ActiveAdmin::new("Shop").notice_timeout(Duration::from_secs(5))
    /// ```
    #[must_use]
    pub fn notice_timeout(mut self, timeout: Duration) -> Self {
        self.notice_timeout = Some(timeout);
        self
    }

    #[must_use]
    pub fn resource(mut self, resource: Resource) -> Self {
        self.resources.push(resource);
        self
    }

    /// Add a card to the dashboard, which becomes the panel's front page.
    #[must_use]
    pub fn card(mut self, card: Card) -> Self {
        self.cards.push(card);
        self
    }

    /// Start a named dashboard group. Add at least one card after it.
    /// Translate the label under `card_dividers` in the app's locale catalog.
    #[must_use]
    pub fn card_divider(mut self, label: &str) -> Self {
        self.card_dividers
            .push((self.cards.len(), label.to_string()));
        self
    }

    /// Ranges picked once for all the cards on the front page, like
    /// [`Dashboard::ranges`]. Translate a label under `dashboard_ranges.week`.
    #[must_use]
    pub fn card_ranges(mut self, ranges: &[(&str, &str)]) -> Self {
        self.card_ranges.set(ranges);
        self
    }

    /// Select this range of [`ActiveAdmin::card_ranges`] first. Otherwise the first
    /// range is used.
    #[must_use]
    pub fn initial_card_range(mut self, range: &str) -> Self {
        self.card_ranges.initial = Some(range.to_string());
        self
    }

    /// Add a dashboard of its own, with a route and a menu entry.
    ///
    /// ```ignore
    /// ActiveAdmin::new("Shop").dashboard(
    ///     Dashboard::new("sales", "Sales")
    ///         .card(Card::value("orders", "Orders", |_| async { Ok(12) })),
    /// )
    /// ```
    #[must_use]
    pub fn dashboard(mut self, dashboard: Dashboard) -> Self {
        self.dashboards.push(dashboard);
        self
    }

    /// Add a page of your own to the menu.
    #[must_use]
    pub fn page(mut self, page: Page) -> Self {
        self.pages.push(page);
        self
    }

    /// Draw the sidebar from this menu instead of each resource's group.
    ///
    /// Anything left out is still there for anyone who may open it; it just
    /// has no entry. A resource, page or dashboard the user may not see is
    /// left out of their menu, and so is a section they fail `.visible` for.
    ///
    /// ```ignore
    /// ActiveAdmin::new("Shop").menu(
    ///     Menu::new()
    ///         .section("Shop", |section| {
    ///             section.resource("products").resource("orders").collapsed()
    ///         })
    ///         .link("Docs", "https://example.com", MenuTarget::External),
    /// )
    /// ```
    #[must_use]
    pub fn menu(mut self, menu: Menu) -> Self {
        self.menu = Some(menu);
        self
    }

    /// Links in the account menu, above the language and sign-out. Sign-out
    /// stays. A link someone may not see is left out.
    ///
    /// ```ignore
    /// .profile_menu(
    ///     MenuBar::new().link("Account", "/account", MenuTarget::Here),
    /// )
    /// ```
    #[must_use]
    pub fn profile_menu(mut self, menu: MenuBar) -> Self {
        self.profile_menu = Some(menu);
        self
    }

    /// Links along the top of the page, in this order. An `http` link opens
    /// in a new tab.
    ///
    /// ```ignore
    /// .header_menu(
    ///     MenuBar::new().link("Docs", "https://example.com", MenuTarget::External),
    /// )
    /// ```
    #[must_use]
    pub fn header_menu(mut self, menu: MenuBar) -> Self {
        self.header_menu = Some(menu);
        self
    }

    /// Replace the initial Home breadcrumb. Pass an empty list to omit it.
    #[must_use]
    pub fn breadcrumbs(mut self, crumbs: impl IntoIterator<Item = crate::Breadcrumb>) -> Self {
        self.breadcrumbs = Some(crumbs.into_iter().collect());
        self
    }

    /// Run your own JavaScript in the panel, before it draws anything. Use it
    /// to register your [`Page`]s, [`Field::component`](crate::Field::component)
    /// renderers, and [`Card::component`](crate::Card::component) renderers.
    /// It's served to anyone, so keep secrets out of it.
    ///
    /// ```ignore
    /// .script(include_str!("admin.js"))
    /// ```
    #[must_use]
    pub fn script(mut self, javascript: &str) -> Self {
        self.scripts.push(javascript.to_string());
        self
    }

    /// Register a list layout rendered by an app script. Resources opt in
    /// with their own view_type declaration.
    #[must_use]
    pub fn view_type(mut self, key: &str, label: &str) -> Self {
        self.view_types.push((key.to_string(), label.to_string()));
        self
    }

    /// Serve the app's stylesheet on every panel page, after the panel CSS.
    /// The stylesheet is public, including on the sign-in page.
    /// An empty or malformed stylesheet makes `ActiveAdmin::mount` fail.
    ///
    /// ```ignore
    /// .style(include_str!("admin.css"))
    /// ```
    #[must_use]
    pub fn style(mut self, css: &str) -> Self {
        self.style = Some(css.to_string());
        self
    }

    /// Send a `Content-Security-Policy` with the panel's pages, so the browser
    /// runs nothing but the panel's own files and yours. See [`Csp`](crate::Csp).
    /// A policy that loosens `script-src` or `style-src` makes
    /// `ActiveAdmin::mount` fail.
    ///
    /// ```ignore
    /// .csp(Csp::strict())
    /// ```
    #[must_use]
    pub fn csp(mut self, policy: crate::Csp) -> Self {
        self.csp = Some(policy);
        self
    }

    /// Keep a history of what's done through the panel, and show it on each
    /// record's page. The entity's table needs `id`, `subject_table`,
    /// `subject_id`, `action`, `user_pid`, `changes` (nullable JSON) and
    /// `created_at`; `cargo activeadmin history` creates it.
    ///
    /// ```ignore
    /// .history::<admin_changes::Entity, admin_changes::ActiveModel>()
    /// ```
    #[must_use]
    pub fn history<E, A>(mut self) -> Self
    where
        E: EntityTrait,
        E::Column: FromStr,
        E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
        A: ActiveModelTrait<Entity = E>
            + ActiveModelBehavior
            + TryIntoModel<E::Model>
            + Send
            + 'static,
    {
        self.history = Some(Arc::new(SeaRepo::<E, A>::new()));
        self
    }

    /// Use the app's table for record comments. Opt resources in separately
    /// with [`Resource::comments`].
    #[must_use]
    pub fn comments<E, A>(mut self) -> Self
    where
        E: EntityTrait,
        E::Column: FromStr,
        E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
        A: ActiveModelTrait<Entity = E>
            + ActiveModelBehavior
            + TryIntoModel<E::Model>
            + Send
            + 'static,
    {
        self.comments = Some(Arc::new(SeaRepo::<E, A>::new()));
        self
    }

    /// Let users save a list as it is, with its search, filters, sorting, tab
    /// and columns, under a name, and open it again from a **Views** menu. A
    /// view is private to its owner unless they share it, which only those who
    /// may update the resource can do; everyone who may read the resource then
    /// has it. Opening one is only the list asked for in the same way, so
    /// what the user may reach is what they may reach anyway.
    ///
    /// The table needs `resource`, `name`, `owner_pid` and `query` (text),
    /// `shared` (boolean) and `columns` (JSON, may be null).
    ///
    /// ```ignore
    /// .saved_views::<admin_views::Entity, admin_views::ActiveModel>()
    /// ```
    #[must_use]
    pub fn saved_views<E, A>(mut self) -> Self
    where
        E: EntityTrait,
        E::Column: FromStr,
        E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
        A: ActiveModelTrait<Entity = E>
            + ActiveModelBehavior
            + TryIntoModel<E::Model>
            + Send
            + 'static,
    {
        self.saved_views = Some(Arc::new(SeaRepo::<E, A>::new()));
        self
    }

    /// Keep, in a table of the app's, who is editing which record, for the
    /// resources that are [`lockable`](crate::Resource::lockable).
    ///
    /// The table needs `resource` and `record_id` (text), `owner_pid` (text)
    /// and `expires_at` (a timestamp with a time zone);
    /// `cargo activeadmin locks` creates it.
    ///
    /// ```ignore
    /// .locks::<admin_locks::Entity, admin_locks::ActiveModel>()
    /// ```
    #[must_use]
    pub fn locks<E, A>(mut self) -> Self
    where
        E: EntityTrait,
        E::Column: FromStr,
        E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
        A: ActiveModelTrait<Entity = E>
            + ActiveModelBehavior
            + TryIntoModel<E::Model>
            + Send
            + 'static,
    {
        self.edit_locks = Some(Arc::new(SeaRepo::<E, A>::new()));
        self
    }

    /// Keep, in a table of the app's, what each record held after each save,
    /// for the resources that keep [`versions`](crate::Resource::versions).
    ///
    /// The table needs `resource`, `record_id` and `user_pid` (text),
    /// `snapshot` (JSON) and `created_at` (a timestamp);
    /// `cargo activeadmin versions` creates it.
    ///
    /// ```ignore
    /// .versions::<admin_versions::Entity, admin_versions::ActiveModel>()
    /// ```
    #[must_use]
    pub fn versions<E, A>(mut self) -> Self
    where
        E: EntityTrait,
        E::Column: FromStr,
        E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
        A: ActiveModelTrait<Entity = E>
            + ActiveModelBehavior
            + TryIntoModel<E::Model>
            + Send
            + 'static,
    {
        self.versions = Some(Arc::new(SeaRepo::<E, A>::new()));
        self
    }

    /// Keep roles in a table: each says, for every resource, which of `Read`,
    /// `Create`, `Update` and `Delete` its members may do, and which fields
    /// they may not see or change. The panel gets a **Roles** page, for
    /// superadmins, to set them up and say who is in each. The table needs
    /// `name` (text), `superadmin` (boolean), `permissions` (JSON) and
    /// `members` (JSON); see the docs for a migration.
    ///
    /// What a role allows comes on top of [`ActiveAdmin::authorize`], a
    /// resource's [`authorize`](crate::Resource::authorize) rule and its
    /// fields' `visible_if` and `editable_if`: all must say yes. A user in no
    /// role may do nothing. While no superadmin role has a member, every
    /// user let in is a superadmin, so that there is someone to set it up.
    ///
    /// ```ignore
    /// .roles::<admin_roles::Entity, admin_roles::ActiveModel>()
    /// ```
    #[must_use]
    pub fn roles<E, A>(mut self) -> Self
    where
        E: EntityTrait,
        E::Column: FromStr,
        E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
        A: ActiveModelTrait<Entity = E>
            + ActiveModelBehavior
            + TryIntoModel<E::Model>
            + Send
            + 'static,
    {
        let repo: Arc<dyn Repo> = Arc::new(SeaRepo::<E, A>::new());
        self.roles = Some(Arc::new(crate::resource::Roles::new(repo)));
        self
    }

    /// Let users sign in in two steps: after their password, a code from an
    /// authenticator app, or a recovery code. The table needs `pid` (text,
    /// unique), `secret` (text), `enabled` (boolean), `recovery_codes` (JSON)
    /// and `last_step` (nullable integer): see the docs for a migration.
    /// Users turn it on for themselves from the menu at the foot of the
    /// sidebar; see [`ActiveAdmin::require_mfa`] to make them.
    ///
    /// The second step is checked on every request to the panel, and is good
    /// for 12 hours of one sign-in. Five wrong codes in a row lock the user out
    /// for five minutes. The recovery codes are kept as hashes.
    ///
    /// ```ignore
    /// .mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>()
    /// ```
    #[must_use]
    pub fn mfa<E, A>(mut self) -> Self
    where
        E: EntityTrait,
        E::Column: FromStr,
        E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
        A: ActiveModelTrait<Entity = E>
            + ActiveModelBehavior
            + TryIntoModel<E::Model>
            + Send
            + 'static,
    {
        self.mfa = Some(Arc::new(SeaRepo::<E, A>::new()));
        self
    }

    /// Have everyone who uses the panel set the second step up before they
    /// go on, and not turn it off. Needs [`ActiveAdmin::mfa`].
    #[must_use]
    pub fn require_mfa(mut self) -> Self {
        self.mfa_required = true;
        self
    }

    /// A page with everything in the history, newest first, to filter by
    /// person, resource, event and day. It is shown to the users `check`
    /// allows, given their `pid`, and to nobody without this. What each of
    /// them finds on it still follows the resources' read rules, rows and
    /// fields. Needs [`history`](ActiveAdmin::history).
    #[must_use]
    pub fn audit_log<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.audit_log = Some(Box::new(move |ctx, pid| Box::pin(check(ctx, pid))));
        self
    }

    pub fn declares_audit_log(&self) -> bool {
        self.audit_log.is_some()
    }

    pub async fn shows_audit_log(&self, ctx: &Context, pid: &str) -> bool {
        match &self.audit_log {
            Some(check) => check(ctx.clone(), pid.to_string()).await,
            None => false,
        }
    }

    /// Tell a URL when records are created, changed or deleted: a signed
    /// `POST` for each, sent in the background and tried again if it fails.
    /// Needs [`webhook_deliveries`](ActiveAdmin::webhook_deliveries). See
    /// `docs/webhooks.md` for what is sent and how to verify it.
    ///
    /// ```ignore
    /// .webhook(
    ///     Webhook::new("https://example.com/hooks/admin")
    ///         .on([Event::Created, Event::Deleted])
    ///         .secret(secret),
    /// )
    /// ```
    #[must_use]
    pub fn webhook(mut self, webhook: crate::webhooks::Webhook) -> Self {
        self.webhooks.push(webhook);
        self
    }

    /// Where each attempt to deliver a [`webhook`](ActiveAdmin::webhook) is
    /// written down: a table with `delivery_id`, `url`, `event`, `resource`,
    /// `record_id`, `attempt`, `status`, `delivered`, `response` and
    /// `created_at`; `cargo activeadmin webhooks` creates it.
    ///
    /// ```ignore
    /// .webhook_deliveries::<admin_webhook_deliveries::Entity, admin_webhook_deliveries::ActiveModel>()
    /// ```
    #[must_use]
    pub fn webhook_deliveries<E, A>(mut self) -> Self
    where
        E: EntityTrait,
        E::Column: FromStr,
        E::Model: Serialize + DeserializeOwned + IntoActiveModel<A> + Send + Sync,
        A: ActiveModelTrait<Entity = E>
            + ActiveModelBehavior
            + TryIntoModel<E::Model>
            + Send
            + 'static,
    {
        self.webhook_deliveries = Some(Arc::new(SeaRepo::<E, A>::new()));
        self
    }

    /// A page listing the delivery attempts, newest first. It is shown to the
    /// users `check` allows, given their `pid`, and to nobody without this.
    /// Each of them finds on it only records they may read. Needs
    /// [`webhook_deliveries`](ActiveAdmin::webhook_deliveries).
    #[must_use]
    pub fn webhook_log<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.webhook_log = Some(Box::new(move |ctx, pid| Box::pin(check(ctx, pid))));
        self
    }

    /// Try a failed [`webhook`](ActiveAdmin::webhook) delivery `times` more, the
    /// first after `backoff` and each later one after twice as long, up to an
    /// hour. Without this, 8 more times, starting after 30 seconds.
    #[must_use]
    pub fn webhook_retries(mut self, times: u32, backoff: Duration) -> Self {
        self.webhook_retries = crate::webhooks::Retries { times, backoff };
        self
    }

    pub fn declares_webhook_log(&self) -> bool {
        self.webhook_log.is_some()
    }

    pub async fn shows_webhook_log(&self, ctx: &Context, pid: &str) -> bool {
        match &self.webhook_log {
            Some(check) => check(ctx.clone(), pid.to_string()).await,
            None => false,
        }
    }

    /// Tell open panels when records change, without them asking: a list says
    /// there are updates, a record page offers to refresh, and the Edit form
    /// warns that someone else saved the record. What the panel and the REST
    /// API change is announced; see [`Realtime`](crate::Realtime) for what your
    /// own code changes, and for several server processes.
    ///
    /// ```ignore
    /// ActiveAdmin::new("Shop").realtime()
    /// ```
    #[must_use]
    pub fn realtime(self) -> Self {
        self.realtime_with(crate::Realtime::new())
    }

    /// The same, through a [`Realtime`](crate::Realtime) the app keeps.
    #[must_use]
    pub fn realtime_with(mut self, realtime: crate::Realtime) -> Self {
        self.realtime = Some(realtime);
        self
    }

    /// When a record is deleted for good, keep what its fields held in the
    /// history. Off unless asked for: it means deleting a record does not
    /// remove its data from your database. Passwords are never kept. Needs
    /// [`history`](ActiveAdmin::history).
    #[must_use]
    pub fn keep_deleted_values(mut self) -> Self {
        self.keep_deleted_values = true;
        self
    }

    /// Let everyone who may use the panel do everything with the resources
    /// that have no [`Resource::authorize`] rule or
    /// [`Policy`](crate::Policy). Without this such a resource is closed, so
    /// that a forgotten rule shows nothing to anyone, and `mount` logs its name.
    ///
    /// Changes nothing in a panel with [`roles`](ActiveAdmin::roles), where
    /// what no role allows is refused.
    #[must_use]
    pub fn open_by_default(mut self) -> Self {
        self.open_by_default = true;
        self
    }

    /// Does nothing: a resource without a rule is closed already.
    #[deprecated(note = "this is the default now, so the call can go")]
    #[must_use]
    pub fn explicit_authorization(self) -> Self {
        self
    }

    /// Put every field's label above it, on record pages and in forms, as
    /// [`Field::stacked`](crate::Field::stacked) does for one field.
    /// [`Field::label_beside`](crate::Field::label_beside) leaves one out.
    #[must_use]
    pub fn stacked_fields(mut self) -> Self {
        self.stacked_fields = true;
        self
    }

    fn lay_out_fields(&mut self) {
        for resource in &mut self.resources {
            // It works, and may be meant, so it's said rather than refused.
            for row in resource.unfilled_rows() {
                tracing::warn!(
                    target: "loco_rs::station",
                    resource = %resource.name,
                    fields = %row.join(", "),
                    "field widths don't add up to a whole row, so the rest of it stays blank"
                );
            }
            if self.stacked_fields {
                for field in &mut resource.fields {
                    field.look.stacked.get_or_insert(true);
                }
            }
        }
    }

    /// Note which resources have no rule, and close them unless told not to.
    fn find_unruled(&mut self) {
        if self.roles.is_some() {
            return;
        }
        for resource in &mut self.resources {
            if resource.close_if_unruled(!self.open_by_default) {
                self.unruled.push(resource.name.clone());
            }
        }
        if !self.open_by_default && !self.unruled.is_empty() {
            tracing::warn!(
                target: "loco_rs::station",
                resources = %self.unruled.join(", "),
                "admin resources without an `authorize` rule are closed to everyone; add a rule, or `open_by_default` to the panel"
            );
        }
    }

    /// A user's name, given their `pid`. Used in history and in the account
    /// menu when [`ActiveAdmin::user_profile`] doesn't provide a name.
    /// Without either name, the history shows the `pid` and the menu says "Account".
    #[must_use]
    pub fn user_name<F, Fut>(mut self, name: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Option<String>> + Send + 'static,
    {
        self.user_name = Some(Box::new(move |ctx, pid| Box::pin(name(ctx, pid))));
        self
    }

    /// Decide who may use the panel, given the signed-in user's `pid`.
    #[must_use]
    pub fn authorize<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.authorize = Box::new(move |ctx, pid| Box::pin(check(ctx, pid)));
        self
    }

    /// Build app data once per signed-in request. Existing callbacks read it
    /// from [`Context::shared`]. The builder receives the identity context
    /// and can inspect [`Context::request`].
    #[must_use]
    pub fn context<F, Fut, T>(self, build: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = T> + Send + 'static,
        T: Send + Sync + 'static,
    {
        self.try_context(move |ctx, pid| {
            let value = build(ctx, pid);
            async move { Ok(value.await) }
        })
    }

    /// Build app data with a fallible lookup. A failure ends the request
    /// before the panel runs its policy and data callbacks.
    #[must_use]
    pub fn try_context<F, Fut, T>(mut self, build: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<T, String>> + Send + 'static,
        T: Send + Sync + 'static,
    {
        self.context_factory = match self.context_factory {
            Ok(None) => Ok(Some(Box::new(move |ctx, pid| {
                let value = build(ctx, pid);
                Box::pin(async move { value.await.map(|data| Arc::new(data) as _) })
            }))),
            _ => Err("a request context builder can only be declared once"),
        };
        self
    }

    /// Offer a configuration status page at `/admin/status` to viewers that
    /// pass this rule as well as [`ActiveAdmin::authorize`].
    #[must_use]
    pub fn status_page<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.status_page = Some(Box::new(move |ctx, pid| Box::pin(check(ctx, pid))));
        self
    }

    pub async fn shows_status(
        &self,
        ctx: &Context,
        pid: &str,
        role: Option<crate::StaffRole>,
    ) -> bool {
        match &self.status_page {
            Some(check) => check(ctx.clone(), pid.to_string()).await,
            None => role.is_some(),
        }
    }

    /// Give the developers of the app a Raw tab on record pages, a page of the
    /// columns no field declares and a reference of the resources. Off unless
    /// declared; `check` says who gets them, given their `pid`, and is asked on
    /// every request. Say `false` if it can't be told.
    ///
    /// It adds no access: what a user may read is what they could read before.
    /// Secret values are masked; see [`Resource::mask_columns`](crate::Resource::mask_columns).
    ///
    /// ```ignore
    /// ActiveAdmin::new("App").developer_tools(|ctx, pid| async move { is_developer(&ctx, &pid).await })
    /// ```
    #[must_use]
    pub fn developer_tools<F, Fut>(mut self, check: F) -> Self
    where
        F: Fn(Context, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.developer_tools = Some(Box::new(move |ctx, pid| Box::pin(check(ctx, pid))));
        self
    }

    pub async fn has_developer_tools(&self, ctx: &Context, pid: &str) -> bool {
        match &self.developer_tools {
            Some(check) => check(ctx.clone(), pid.to_string()).await,
            None => false,
        }
    }

    /// Delete uploaded files that no record holds, such as those picked in a
    /// form that was never saved, and pictures no formatted text shows any
    /// more. Only files older than `older_than` go, so one waiting in an open
    /// form is safe. Returns how many were deleted.
    ///
    /// Run it from a task or a scheduled job. Storage must not be shared with
    /// another database, whose records this one can't see.
    ///
    /// ```ignore
    /// let day = Duration::from_secs(24 * 60 * 60);
    /// active_admin().delete_unused_uploads(&ctx, day).await?;
    /// ```
    pub async fn delete_unused_uploads(
        &self,
        ctx: impl Into<Context>,
        older_than: Duration,
    ) -> Result<usize> {
        let ctx = &ctx.into();
        let Some(cutoff) = SystemTime::now().checked_sub(older_than) else {
            return Ok(0);
        };
        if let Some(tenancy) = &self.tenancy {
            let mut deleted = 0;
            for tenant in &tenancy.tenants {
                deleted += self
                    .sweep_uploads(&tenant.app, Some(&tenant.key), cutoff)
                    .await?;
            }
            Ok(deleted)
        } else {
            self.sweep_uploads(ctx, None, cutoff).await
        }
    }

    async fn sweep_uploads(
        &self,
        ctx: &Context,
        tenant: Option<&str>,
        cutoff: SystemTime,
    ) -> Result<usize> {
        let mut swept = HashSet::new();
        let mut deleted = 0;
        for resource in &self.resources {
            for (address, field) in every_field(&resource.fields) {
                // Resources on one table share the folder.
                if field.holds_files() && swept.insert((resource.repo.table(), address.clone())) {
                    deleted += resource
                        .sweep_uploads(ctx, &address, field, cutoff)
                        .await
                        .map_err(Error::Message)?;
                }
            }
        }
        // Pictures in formatted text may be mentioned by any column that
        // takes them.
        let taking: Vec<(&Resource, String)> = self
            .resources
            .iter()
            .flat_map(|r| {
                let fields = every_field(&r.fields).into_iter();
                let pictures = fields.filter(|(_, f)| f.pictures);
                pictures.map(move |(address, _)| (r, address))
            })
            .collect();
        // A field of items mentions its pictures in the list's column.
        let pictures: Vec<(&Resource, &str)> = taking
            .iter()
            .map(|(r, address)| (*r, split_address(address).0))
            .collect();
        let mut swept = HashSet::new();
        for (resource, address) in &taking {
            if swept.insert((resource.repo.table(), address)) {
                deleted += resource
                    .sweep_pictures(ctx, address, &pictures, tenant, cutoff)
                    .await
                    .map_err(Error::Message)?;
            }
        }
        Ok(deleted)
    }

    /// Mount the panel at a site path, such as `"/backoffice"` or
    /// `"/staff/tools"`. The default is `"/admin"`. A trailing slash is optional.
    /// Use `"/"` to put the panel at the root.
    #[must_use]
    pub fn path(mut self, path: &str) -> Self {
        self.path = path.to_string();
        self
    }

    pub fn base(&self) -> &str {
        self.path.strip_suffix('/').unwrap_or(&self.path)
    }

    /// Uploaded files and history are filed under the table's name alone, so
    /// two tables of that name in different schemas would share them: the
    /// cleanup of one would delete the other's files.
    fn check_shared_table_names(&self) -> Result<()> {
        let kept = self.history.is_some() || self.comments.is_some() || self.versions.is_some();
        let files = |r: &Resource| {
            every_field(&r.fields)
                .into_iter()
                .any(|(_, field)| field.holds_files() || field.pictures)
        };
        let tables: Vec<&Resource> = self.resources.iter().filter(|r| !r.repo.custom()).collect();
        for (at, one) in tables.iter().enumerate() {
            for other in &tables[at + 1..] {
                let schema = |r: &Resource| r.repo.schema().map(|s| s.to_string());
                let public = |r: &Resource| schema(r).unwrap_or_else(|| "public".into());
                if one.repo.table() == other.repo.table()
                    && public(one) != public(other)
                    && (kept || files(one) || files(other))
                {
                    return Err(Error::Message(format!(
                        "activeadmin: resources `{}` and `{}` are on tables both named `{}` in \
                         different schemas, which would share uploaded files and history",
                        one.name,
                        other.name,
                        one.repo.table()
                    )));
                }
            }
        }
        Ok(())
    }

    /// Everything `mount_with` does before it touches a router: check the
    /// declarations, fill in the defaults and load the locales. The HTTP
    /// adapter builds the routes from what this returns.
    pub fn prepare(mut self, context: &Context) -> Result<Prepared> {
        let density = self
            .density
            .as_ref()
            .copied()
            .map_err(|error| Error::Message(format!("activeadmin: `density`: {error}")))?;
        self.check_page_sizes()?;
        self.map_resources()?;
        for resource in &mut self.resources {
            resource.apply_discovery().map_err(|error| {
                Error::Message(format!("admin resource `{}`: {error}", resource.name))
            })?;
        }
        self.check_shared_table_names()?;
        if let Some(defaults) = self.field_defaults.take() {
            for resource in &mut self.resources {
                resource.fields = std::mem::take(&mut resource.fields)
                    .into_iter()
                    .map(|field| {
                        if field.no_defaults {
                            field
                        } else {
                            let kind = field.kind;
                            defaults(kind, field)
                        }
                    })
                    .collect();
            }
        }
        for resource in &mut self.resources {
            resource.settle_typed_id();
            resource.follow_policies().map_err(|error| {
                Error::Message(format!("admin resource `{}`: {error}", resource.name))
            })?;
        }
        for locale in &self.locales {
            let messages =
                i18n::Messages::load_with(locale, &self.locales_path, &self.added_translations)?;
            self.translations.insert(locale.clone(), Arc::new(messages));
        }
        self.check_plugins()?;
        if let Some(menu) = &mut self.menu {
            if let Some(extension) = self.menu_extension.take() {
                menu.append(extension);
            }
        }
        self.check_view_types()?;
        self.check_declarations()?;
        if let Some(path) = &self.embed_route {
            self.embed_route = Some(
                crate::embed::normalize_route(path).expect("checked with the other declarations"),
            );
        }
        self.check_direct_uploads(context)?;
        self.check_authentication()?;
        self.check_cursors()?;
        self.appearance
            .check()
            .map_err(|error| Error::Message(format!("activeadmin: {error}")))?;
        let editor_links = self.editor_links(&context.environment)?;
        let repos: Vec<_> = self
            .resources
            .iter()
            .map(|r| (r.name.clone(), r.repo.clone()))
            .collect();
        if let Some(sqids) = &self.obfuscate_ids {
            let coder = std::sync::Arc::new(sqids.clone());
            for resource in &mut self.resources {
                resource.ids = Some(coder.clone());
            }
        }
        for resource in &mut self.resources {
            resource.place_currencies();
            resource.place_through(&repos);
            if let Some(rows) = self.per_page {
                resource.usual_page_size = rows;
            }
            if let Some(steps) = &self.per_page_steps {
                resource.page_steps.clone_from(steps);
            }
        }
        self.find_unruled();
        if let Some(roles) = &self.roles {
            for resource in &mut self.resources {
                resource.follow_roles(roles);
            }
        }
        self.check_path()?;
        if let Some(assistant) = &self.assistant {
            assistant.check(&self).map_err(Error::Message)?;
        }
        if let Some(api) = &self.rest_api {
            api.check(&self).map_err(Error::Message)?;
        }
        self.check_layout()?;
        self.lay_out_fields();
        self.check_icons()?;
        let base = self.base();
        if base != DEFAULT_PATH {
            let base: Arc<str> = base.into();
            for field in self
                .resources
                .iter_mut()
                .flat_map(|resource| &mut resource.fields)
            {
                field.set_picture_base(&base);
            }
        }
        self.check_style()?;
        if let Some(wrong) = self.csp.as_ref().and_then(crate::Csp::wrong) {
            return Err(Error::Message(format!("activeadmin: `csp`: {wrong}")));
        }
        Ok(Prepared {
            active_admin: self,
            density,
            editor_links,
        })
    }

    fn check_path(&self) -> Result<()> {
        if !self.path.is_empty() && valid_base(self.base()) {
            return Ok(());
        }
        let messages = &self.translations[&self.locales[0]];
        let message = messages.t(
            "errors.panel_path",
            &[("path", &format!("{:?}", self.path))],
        );
        Err(Error::Message(format!("activeadmin: `path`: {message}")))
    }

    fn check_style(&self) -> Result<()> {
        let messages = &self.translations[&self.locales[0]];
        let report = |key, args: &[(&str, &str)]| {
            Error::Message(format!("activeadmin: `style`: {}", messages.t(key, args)))
        };
        for css in self.plugins.styles.iter().chain(self.style.iter()) {
            if css.trim().is_empty() {
                return Err(report("errors.custom_style_empty", &[]));
            }
            lightningcss::stylesheet::StyleSheet::parse(css, Default::default()).map_err(
                |error| {
                    report(
                        "errors.custom_style_invalid",
                        &[("reason", &error.to_string())],
                    )
                },
            )?;
        }
        Ok(())
    }

    /// Cursors are sealed with the signing key, which a Loco app has.
    fn check_cursors(&self) -> Result<()> {
        let sealed = |r: &&Resource| r.pagination == Pagination::Cursor;
        let keyed = self
            .signing_key
            .as_deref()
            .is_some_and(|key| !key.trim().is_empty());
        match self.resources.iter().find(sealed) {
            Some(resource) if !keyed => Err(Error::Message(format!(
                "admin resource `{}`: `Pagination::Cursor` needs a signing key: call \
                 `ActiveAdmin::signing_key`, or set a Loco JWT signing secret",
                resource.name
            ))),
            _ => Ok(()),
        }
    }

    fn check_page_sizes(&self) -> Result<()> {
        let holds = |rows: &u64| (1..=MAX_PER_PAGE).contains(rows);
        let wrong = if self.per_page.is_some_and(|rows| !holds(&rows)) {
            "`per_page`"
        } else if self
            .per_page_steps
            .as_ref()
            .is_some_and(|steps| steps.is_empty() || !steps.iter().all(holds))
        {
            "`per_page_steps`"
        } else {
            return Ok(());
        };
        Err(Error::Message(format!(
            "activeadmin: {wrong}: a page holds from 1 to {MAX_PER_PAGE} rows"
        )))
    }
}
