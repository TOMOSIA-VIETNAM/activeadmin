//! What the panel manages. Nothing in here knows about HTTP.

pub(crate) mod page_controls;
pub use page_controls::PageControls;
pub(crate) mod access;
mod autosave;
mod changes;
mod checks;
mod custom_action;
mod declarations;
mod depends;
pub(crate) mod developer;
mod discriminator;
mod drafts;
mod versions;
pub(crate) use drafts::{DRAFT, PUBLISHED};
pub(crate) use list::hierarchy::{days_in, Span};
mod discover;
pub(crate) mod discreet;
mod duplicate;
pub use discover::Discover;
mod field;
pub(crate) use field::hidden::HiddenValue;
mod hooks;
pub(crate) mod impersonate;
mod key;
pub use key::KeyColumns;
mod list;
pub(crate) use list::import as csv_import;
pub(crate) use list::tree::preorder;
mod lock;
mod media;
mod prefill;
mod public_page;
mod record_images;
pub(crate) mod relations;
mod save_destination;
mod section;
mod single;
mod trash;
mod undoable;

use std::{collections::HashMap, str::FromStr, sync::Arc};

use sea_orm::{
    ActiveModelBehavior, ActiveModelTrait, Condition, EntityTrait, IntoActiveModel, TryIntoModel,
};
use serde::{de::DeserializeOwned, Serialize};

use crate::{
    id::IdKind,
    repo::{ArrayRepo, Repo, SeaRepo, SourceRepo},
    Id,
};

pub use access::{Action, FileAction, Rows};
pub(crate) use access::{Role, Roles, ROLE_TABLE};
pub use checks::Errors;
pub(crate) use custom_action::MOST_RECORDS_IN_BACKGROUND;
pub use custom_action::{ActionContext, ActionFile, ActionParent, ActionResult, CustomAction};
pub(crate) use custom_action::{ActionFeedback, FeedbackTone};
pub(crate) use depends::Choices;
pub use discreet::{Discreet, DiscreetLink};
pub(crate) use field::{
    area, array, key_value, picture, repeater, rich_text, safe_name, validate_input,
    validate_labelled, FieldOrder, Tally, Through, Unique, Write, MAX_BYTES,
};
pub use field::{
    Align, Block, CheckboxOption, Choice, DatePickerOptions, Field, FieldActionContext, Kind,
    Language, LocationStorage, Protocol, Target, Tone, View, Width,
};
pub(crate) use hooks::Refused;
pub use hooks::{Deletion, Saved, Saving};
pub(crate) use list::CursorError;
pub use list::Pagination;
pub use list::{
    Breakpoint, CustomFilter, ExportFormat, GridCard, MapLocation, RowControls, SearchRequest,
    Summary,
};
pub(crate) use list::{Searched, SEARCH_UNAVAILABLE};
pub(crate) use list::{MAX_PER_PAGE, MAX_SORT};
pub use relations::{AssocAction, Choosing};
pub(crate) use relations::{HasMany, Link};
pub use save_destination::SaveDestination;
pub use section::{FieldCard, Panel, Sidebar, Step, Tab};

/// One admin page over a table or custom source. Records have an integer, UUID
/// or string `id`, or a [composite key](Resource::primary_key). Several
/// resources may share a table.
#[derive(Clone)]
pub struct Resource {
    pub(crate) name: String,
    pub(crate) discriminator: Option<discriminator::Discriminator>,
    pub(crate) label: String,
    pub(crate) media_file: Option<String>,
    pub(crate) description: Option<String>,
    public_page: Option<public_page::PublicPage>,
    record_images: record_images::RecordImages,
    /// The column that names a record.
    pub(crate) title: Option<String>,
    pub(crate) editor_source: Option<std::path::PathBuf>,
    /// The menu heading it sits under.
    pub(crate) group: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) color: Option<String>,
    pub(crate) hotkey: Option<String>,
    pub(crate) discreet: Vec<Discreet>,
    /// Set by [`Resource::mask_columns`].
    pub(crate) masked_columns: Vec<String>,
    /// Set by [`Resource::unmask_columns`].
    pub(crate) unmasked_columns: Vec<String>,
    pub(crate) fields: Vec<Field>,
    pub(crate) expanded_fields: Vec<String>,
    /// App-drawn content, in declaration order, placed beside the built-in page.
    pub(crate) slots: Vec<(crate::Slot, String)>,
    discover: Option<Discover>,
    pub(crate) sections: Vec<section::Section>,
    pub(crate) section_nav: bool,
    pub(crate) field_cards: Vec<section::CardFace>,
    /// How many sections come before the page's heading, for each time it's placed.
    pub(crate) headers: Vec<usize>,
    pub(crate) has_many: Vec<HasMany>,
    pub(crate) nested_in: Option<relations::NestedIn>,
    pub(crate) has_one: Vec<HasMany>,
    /// The association [`Resource::authorize_association`] applies to.
    pub(crate) last_relation: Option<relations::RelationEnd>,
    pub(crate) misplaced_nested: bool,
    pub(crate) misplaced_expansion: bool,
    pub(crate) misplaced_link_hooks: bool,
    pub(crate) misplaced_association: bool,
    pub(crate) actions: Vec<CustomAction>,
    pub(crate) cards: Vec<crate::Card>,
    pub(crate) action_dividers: Vec<usize>,
    pub(crate) after_create: Option<SaveDestination>,
    pub(crate) after_update: Option<SaveDestination>,
    pub(crate) scopes: Vec<list::Scope>,
    scope_columns: HashMap<String, Vec<String>>,
    /// Filters the app wrote, besides the filterable fields.
    pub(crate) filters: Vec<CustomFilter>,
    mobile_card: Option<Vec<String>>,
    pub(crate) grid: Option<list::Grid>,
    pub(crate) default_grid: bool,
    pub(crate) calendar: Option<list::calendar::Calendar>,
    pub(crate) timeline: Option<String>,
    pub(crate) kanban: Option<list::kanban::Kanban>,
    pub(crate) tree: Option<list::tree::Tree>,
    pub(crate) comments: Option<access::Gate>,
    pub(crate) csv_import: Option<Vec<String>>,
    pub(crate) map: Option<list::MapSource>,
    pub(crate) default_map: bool,
    pub(crate) view_types: Vec<String>,
    pub(crate) default_view_type: Option<String>,
    pub(crate) show_controls: Option<PageControls>,
    pub(crate) index_controls: Option<PageControls>,
    pub(crate) edit_controls: Option<PageControls>,
    pub(crate) row_controls: Option<RowControls>,
    pub(crate) row_tone: Option<list::RowTone>,
    pub(crate) row_actions: Vec<String>,
    /// Set by [`Resource::bulk_editable`].
    bulk: Vec<String>,
    /// Whether the search over every resource looks here.
    pub(crate) global_search: bool,
    /// Set by [`Resource::default_scope`].
    pub(crate) default_scope: Option<String>,
    /// Set by [`Resource::without_all`].
    pub(crate) without_all: bool,
    /// Set by [`Resource::count_scopes`].
    pub(crate) count_scopes: bool,
    /// Set by [`Resource::list_where`].
    list_where: Option<Arc<dyn Fn() -> Condition + Send + Sync>>,
    /// Set by [`Resource::search_with`].
    search_with: Option<list::SearchWith>,
    /// Set by [`Resource::search_ids`].
    search_ids: Option<list::SearchIds>,
    /// Set by [`Resource::search_timeout`].
    search_timeout: Option<std::time::Duration>,
    /// Set by [`Resource::hide_from_menu`].
    pub(crate) hidden_from_menu: bool,
    /// Whether its list can be downloaded.
    pub(crate) exportable: bool,
    /// Set by [`Resource::singleton`]: it has one record, and no list.
    pub(crate) singleton: bool,
    /// Set by [`Resource::reorderable_columns`].
    pub(crate) reorderable_columns: bool,
    /// Set by [`Resource::lockable`]: how long a lock lasts without a sign of life.
    pub(crate) lockable: Option<std::time::Duration>,
    /// Set by [`Resource::impersonate`]: whether this admin may sign in as this record.
    pub(crate) impersonate: Option<impersonate::Rule>,
    /// Set by [`Resource::drafts`]: the status and `published_at` columns.
    pub(crate) drafts: Option<(String, String)>,
    /// Set by [`Resource::versions`]: how many versions of a record to keep.
    pub(crate) versions: Option<usize>,
    /// Set by [`Resource::date_hierarchy`]: the date field the list drills into.
    pub(crate) date_hierarchy: Option<String>,
    /// Set by [`Resource::publish_if`].
    pub(crate) publisher: Option<access::Gate>,
    /// Set by [`Resource::export_formats`]; the first is the usual one.
    pub(crate) export_formats: Vec<ExportFormat>,
    /// Set by [`Resource::export_in_background`].
    pub(crate) export_background: bool,
    /// Set by [`Resource::duplicable`].
    duplicable: bool,
    /// Set by [`Resource::autosave`].
    pub(crate) autosave: Option<std::time::Duration>,
    /// Set by [`Resource::confirm_on_save`].
    pub(crate) confirm_on_save: bool,
    /// Set by [`Resource::duplicate_except`].
    not_copied: Vec<String>,
    /// Set by [`Resource::prefillable`].
    prefilled: Vec<String>,
    /// Set by [`Resource::default_sort`] and [`Resource::then_sort`]: columns,
    /// and whether each descends. Empty means newest first.
    pub(crate) sort: Vec<(String, bool)>,
    pub(crate) position: Option<String>,
    per_page: Option<u64>,
    /// The panel's page size and choices, set at `mount`.
    pub(crate) usual_page_size: u64,
    pub(crate) page_steps: Vec<u64>,
    /// Set by [`Resource::pagination`].
    pub(crate) pagination: Pagination,
    /// Set by [`Resource::group_by`] and [`Resource::default_group`].
    pub(crate) group_by: Vec<String>,
    pub(crate) default_group: Option<String>,
    /// Set by [`Resource::infinite_scroll`].
    pub(crate) infinite_scroll: bool,
    /// Set by [`Resource::defer_filters`].
    pub(crate) defer_filters: bool,
    /// Set by [`Resource::dynamic_filters`].
    pub(crate) dynamic_filters: bool,
    /// Set by [`Resource::refresh_every`].
    pub(crate) refresh_every: Option<std::time::Duration>,
    /// Set by [`Resource::empty_state`]: a title and perhaps a description.
    pub(crate) empty: Option<(String, Option<String>)>,
    /// Set by [`Resource::callout`].
    pub(crate) callouts: Vec<crate::callout::Callout>,
    /// Set by [`Resource::lock_version`]: the column that tells versions apart.
    pub(crate) lock: Option<String>,
    /// Set by [`Resource::soft_delete`]: the column that marks deleted records.
    pub(crate) trash: Option<String>,
    /// Set by [`Resource::undoable_delete`]: how many seconds to wait.
    pub(crate) undo_seconds: Option<u64>,
    /// `None` allows everything.
    rule: Option<access::Rule>,
    /// Set by [`Resource::authorize_record`].
    record_rule: Option<access::RecordRule>,
    /// Set by [`Resource::rows`]; `None` means every row.
    row_rules: Vec<access::RowRule>,
    /// What was set twice though only one can be meant.
    repeated: Option<&'static str>,
    pub(crate) checks: Vec<checks::Check>,
    before_save: Option<hooks::BeforeSave>,
    save_with: Option<hooks::SaveWith>,
    destroy_with: Option<hooks::DeleteHook>,
    after_save: Vec<hooks::AfterSave>,
    before_delete: Vec<hooks::DeleteHook>,
    after_delete: Vec<hooks::DeleteHook>,
    pub(crate) repo: Arc<dyn Repo>,
    /// Set by [`Resource::primary_key`].
    pub(crate) declared_key: Option<Vec<String>>,
    /// Set at mount when the panel hides sequential ids.
    pub(crate) ids: Option<crate::obfuscate::Coder>,
}

impl Resource {
    /// Read records from a source defined by the app, without a SeaORM entity.
    /// The source may also opt in to creating, updating or deleting records.
    pub fn custom(name: &str, label: &str, source: impl crate::CustomRepo) -> Self {
        Self::from_repo(name, label, Arc::new(SourceRepo::new(name, source)))
    }

    /// Browse a fixed array of records through the normal list and Show pages.
    pub fn array(
        name: &str,
        label: &str,
        columns: Vec<crate::SourceColumn>,
        records: Vec<serde_json::Value>,
    ) -> Self {
        Self::custom(name, label, ArrayRepo { columns, records })
    }

    /// `name` appears in URLs, `label` in the interface.
    ///
    /// ```ignore
    /// Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
    ///     .field(Field::text("name").searchable())
    /// ```
    pub fn new<E, A>(name: &str, label: &str) -> Self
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
        Self::from_repo(name, label, Arc::new(SeaRepo::<E, A>::new()))
    }

    pub(crate) fn from_repo(name: &str, label: &str, repo: Arc<dyn Repo>) -> Self {
        Self {
            name: name.to_string(),
            discriminator: None,
            label: label.to_string(),
            media_file: None,
            description: None,
            public_page: None,
            record_images: record_images::RecordImages::default(),
            title: None,
            editor_source: None,
            group: None,
            icon: None,
            color: None,
            hotkey: None,
            discreet: Vec::new(),
            masked_columns: Vec::new(),
            unmasked_columns: Vec::new(),
            fields: Vec::new(),
            expanded_fields: Vec::new(),
            slots: Vec::new(),
            discover: None,
            sections: Vec::new(),
            section_nav: false,
            field_cards: Vec::new(),
            headers: Vec::new(),
            has_many: Vec::new(),
            nested_in: None,
            has_one: Vec::new(),
            last_relation: None,
            misplaced_nested: false,
            misplaced_expansion: false,
            misplaced_link_hooks: false,
            misplaced_association: false,
            actions: Vec::new(),
            cards: Vec::new(),
            action_dividers: Vec::new(),
            after_create: None,
            after_update: None,
            scopes: Vec::new(),
            scope_columns: HashMap::new(),
            filters: Vec::new(),
            mobile_card: None,
            grid: None,
            default_grid: false,
            calendar: None,
            timeline: None,
            kanban: None,
            tree: None,
            comments: None,
            csv_import: None,
            map: None,
            default_map: false,
            view_types: Vec::new(),
            default_view_type: None,
            show_controls: None,
            index_controls: None,
            edit_controls: None,
            row_controls: None,
            row_tone: None,
            row_actions: Vec::new(),
            bulk: Vec::new(),
            callouts: Vec::new(),
            empty: None,
            defer_filters: false,
            dynamic_filters: false,
            refresh_every: None,
            global_search: true,
            hidden_from_menu: false,
            list_where: None,
            search_with: None,
            search_ids: None,
            search_timeout: None,
            default_scope: None,
            without_all: false,
            count_scopes: false,
            exportable: false,
            singleton: false,
            reorderable_columns: false,
            lockable: None,
            impersonate: None,
            drafts: None,
            versions: None,
            date_hierarchy: None,
            publisher: None,
            export_formats: vec![ExportFormat::Csv],
            export_background: false,
            duplicable: false,
            autosave: None,
            confirm_on_save: false,
            not_copied: Vec::new(),
            prefilled: Vec::new(),
            sort: Vec::new(),
            position: None,
            per_page: None,
            usual_page_size: list::PER_PAGE,
            page_steps: list::PAGE_SIZES.to_vec(),
            pagination: Pagination::Numbered,
            infinite_scroll: false,
            group_by: Vec::new(),
            default_group: None,
            lock: None,
            trash: None,
            undo_seconds: None,
            rule: None,
            record_rule: None,
            row_rules: Vec::new(),
            repeated: None,
            checks: Vec::new(),
            before_save: None,
            save_with: None,
            destroy_with: None,
            after_save: Vec::new(),
            before_delete: Vec::new(),
            after_delete: Vec::new(),
            repo,
            declared_key: None,
            ids: None,
        }
    }

    /// Ask for confirmation before sending a create or update from the form.
    #[must_use]
    pub fn confirm_on_save(mut self) -> Self {
        self.confirm_on_save = true;
        self
    }

    /// Call each record by this column on its pages, instead of `#12`.
    ///
    /// ```ignore
    /// .title("name")
    /// ```
    #[must_use]
    pub fn title(mut self, column: &str) -> Self {
        self.title = Some(column.to_string());
        self
    }

    /// Put it under a heading in the menu, with others of the same group.
    #[must_use]
    pub fn group(mut self, group: &str) -> Self {
        self.group = Some(group.to_string());
        self
    }

    /// The picture before its name in the menu: the name of one the panel draws
    /// (`"box"`, `"users"`, …; see `docs/resources.md`), the address of one your
    /// app serves (`"/static/icons/box.svg"`), or an emoji.
    ///
    /// ```ignore
    /// .icon("box")
    /// ```
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// A six-digit hex accent for the resource's menu entry and page headings.
    #[must_use]
    pub fn color(mut self, color: &str) -> Self {
        self.color = Some(color.to_owned());
        self
    }

    /// Open the list from its visible menu entry. For example, `"g p"` means
    /// press g, then p. Accepts one to three lowercase letters or digits
    /// separated by single spaces.
    #[must_use]
    pub fn hotkey(mut self, keys: &str) -> Self {
        self.hotkey = Some(keys.to_owned());
        self
    }

    /// Leave it out of the menu, for records reached from somewhere else: the
    /// lines of an order, say. Its pages, `belongs_to` choices, `has_many`
    /// lists and the search work as before, and so does who may do what: this
    /// keeps nobody out.
    #[must_use]
    pub fn hide_from_menu(mut self) -> Self {
        self.hidden_from_menu = true;
        self
    }

    /// Run the list's filters only when the user presses Apply (or Enter in a
    /// box), not at each change. For a big table, where each step would be a
    /// slow query. The chips of what is applied, and "Clear all", work at once.
    ///
    /// ```ignore
    /// orders::resource().defer_filters()
    /// ```
    #[must_use]
    pub fn defer_filters(mut self) -> Self {
        self.defer_filters = true;
        self
    }

    /// Let a person add conditions on the filterable fields, besides the
    /// filters declared on those fields.
    ///
    /// Each condition is a field, an operator and a value. Conditions combine
    /// with and, and with the declared filters. The value is a bound
    /// parameter. See `docs/lists.md`.
    ///
    /// ```ignore
    /// products::resource().dynamic_filters()
    /// ```
    #[must_use]
    pub fn dynamic_filters(mut self) -> Self {
        self.dynamic_filters = true;
        self
    }

    /// Refresh open lists in the background after this interval, keeping the
    /// current query and selected rows. The interval must fit a browser timer.
    #[must_use]
    pub fn refresh_every(mut self, interval: std::time::Duration) -> Self {
        self.refresh_every = Some(interval);
        self
    }

    /// What to say in place of "Nothing here yet." when the list is empty
    /// because there are no records. A list that is empty because of a search,
    /// a filter or a scope keeps saying "Nothing matches" and offers to clear
    /// them. The "New" button stays for those who may create.
    ///
    /// Both can be translated: `resources.products.empty_title` and
    /// `empty_text` in your locale files.
    ///
    /// ```ignore
    /// products::resource().empty_state("No products yet", "Create the first one to see it here")
    /// ```
    #[must_use]
    pub fn empty_state(mut self, title: &str, description: &str) -> Self {
        let description = Some(description.to_string()).filter(|d| !d.trim().is_empty());
        self.empty = Some((title.to_string(), description));
        self
    }

    /// Box a message above this resource's list, and, if it is bound to
    /// records with [`Callout::only_when`](crate::Callout::only_when), above
    /// the page of each record it holds for.
    #[must_use]
    pub fn callout(mut self, callout: crate::callout::Callout) -> Self {
        self.callouts.push(callout);
        self
    }

    /// Leave it out of the search over every resource. Its own list keeps its
    /// search box.
    #[must_use]
    pub fn hide_from_global_search(mut self) -> Self {
        self.global_search = false;
        self
    }

    /// Draw the app's own content at `place`, from the script registered as
    /// `key`:
    ///
    /// ```js
    /// activeadmin.slot('product-chart', {
    ///   render(el, subject) { el.textContent = subject.name ?? ''; },
    /// });
    /// ```
    ///
    /// On a list, `subject` is `{ rows, page, total, total_pages, more }`.
    /// On a record page or a form, it is the record. Register the script with
    /// [`ActiveAdmin::script`](crate::ActiveAdmin::script).
    #[must_use]
    pub fn slot(mut self, place: crate::Slot, key: &str) -> Self {
        self.slots.push((place, key.to_string()));
        self
    }

    /// Add a field. It's required if its column is `NOT NULL`, unless it's
    /// a checkbox, read-only, or marked [`Field::optional`].
    #[must_use]
    pub fn field(mut self, mut field: Field) -> Self {
        if field.kind == Kind::Hidden {
            field.hidden_value = self.repo.hidden_value(&field.key);
        }
        let not_null = self.field_nullable(&field) == Some(false);
        if not_null
            && !field.optional
            && !field.readonly
            && !matches!(field.kind, Kind::Boolean | Kind::Stamp)
        {
            field.required = true;
        }
        let point = field.focal_companion();
        self.fields.push(field);
        match point {
            Some(point) => self.field(point),
            None => self,
        }
    }

    /// Open existing records in the context of a parent's `has_many` list.
    ///
    /// The key is this resource's `belongs_to` field. Its value stays fixed
    /// while editing a record at its nested address.
    #[must_use]
    pub fn nested_in(mut self, resource: &str, key: &str) -> Self {
        self.nested_in = Some(relations::NestedIn {
            resource: resource.into(),
            key: key.into(),
        });
        self
    }

    /// On a record's page, list the rows of `resource` that point at it
    /// through `key`. That resource must declare `key` as a `belongs_to`
    /// field.
    ///
    /// ```ignore
    /// // in the `categories` resource
    /// .has_many("products", "category_id")
    /// ```
    #[must_use]
    pub fn has_many(self, resource: &str, key: &str) -> Self {
        self.related_list(resource, key, false, false)
    }

    /// List the child records and let administrators attach an existing record
    /// or detach one. The child's belongs-to field must be editable and nullable.
    #[must_use]
    pub fn has_many_attachable(self, resource: &str, key: &str) -> Self {
        self.related_list(resource, key, false, true)
    }

    /// Like [`has_many`](Self::has_many), with a panel the user opens to load
    /// its records. The browser keeps the user's choice for this association.
    #[must_use]
    pub fn has_many_lazy(self, resource: &str, key: &str) -> Self {
        self.related_list(resource, key, true, false)
    }

    /// Also show the preceding `has_many` in a collapsible list row.
    #[must_use]
    pub fn expandable_on_index(mut self) -> Self {
        if matches!(self.last_relation, Some(relations::RelationEnd::Many)) {
            if let Some(relation) = self.has_many.last_mut().filter(|r| !r.expandable_on_index) {
                relation.expandable_on_index = true;
                return self;
            }
        }
        self.misplaced_expansion = true;
        self
    }

    /// Edit child records through the preceding `has_many` association.
    #[must_use]
    pub fn nested(mut self, options: relations::Nested) -> Self {
        match self.has_many.last_mut() {
            Some(current) if current.nested.is_none() => current.nested = Some(options),
            _ => self.misplaced_nested = true,
        }
        self
    }

    /// Show one child record linked by its unique belongs-to field.
    #[must_use]
    pub fn has_one(mut self, resource: &str, key: &str) -> Self {
        self.has_one.push(HasMany {
            resource: resource.into(),
            key: key.into(),
            lazy: false,
            attachable: false,
            expandable_on_index: false,
            nested: None,
            hooks: Default::default(),
            rule: None,
        });
        self.last_relation = Some(relations::RelationEnd::One);
        self
    }

    fn related_list(mut self, resource: &str, key: &str, lazy: bool, attachable: bool) -> Self {
        self.has_many.push(HasMany {
            resource: resource.to_string(),
            key: key.to_string(),
            lazy,
            attachable,
            expandable_on_index: false,
            nested: None,
            hooks: Default::default(),
            rule: None,
        });
        self.last_relation = Some(relations::RelationEnd::Many);
        self
    }

    /// A string id the user types is theirs to choose once: it's unique, and
    /// can't be changed afterwards.
    pub(crate) fn settle_typed_id(&mut self) {
        // So are the columns of a composite key.
        if let Some(key) = &self.declared_key {
            for field in &mut self.fields {
                if field.writable() && key.iter().any(|column| column == field.column_name()) {
                    field.lock_on_edit = true;
                }
            }
            return;
        }
        if self.repo.id_kind("id") != Some(IdKind::Text) {
            return;
        }
        for field in &mut self.fields {
            if field.key == "id" && field.writable() {
                field.lock_on_edit = true;
                field
                    .constraints
                    .unique
                    .get_or_insert(Unique { within: None });
            }
        }
    }

    /// What kind of id this table's records have.
    pub(crate) fn id_kind(&self) -> IdKind {
        // `mount` refuses a table whose `id` can't be one.
        self.repo.id_kind("id").unwrap_or(IdKind::Int)
    }

    /// Whether `id` is the kind this table's ids are.
    pub(crate) fn takes(&self, id: Id) -> bool {
        self.cast(id) == Some(id)
    }

    /// `id`, whoever made it, as this table holds it.
    pub(crate) fn cast(&self, id: Id) -> Option<Id> {
        self.id_kind()
            .cast(id)
            .filter(|id| self.repo.names_record(*id))
    }

    /// The `id` of one of this resource's rows.
    pub(crate) fn row_id(&self, row: &serde_json::Value) -> Option<Id> {
        self.repo.read_id("id", row)
    }

    /// An id of this resource, as written in an address.
    ///
    /// With obfuscation on, an integer id is a sqid. The bare number is not
    /// accepted, so a guessed `/products/1` is not found. Internal callers
    /// that already hold an [`Id`] write it back with [`Resource::address`].
    pub(crate) fn id(&self, text: &str) -> Option<Id> {
        if let Some(coder) = &self.ids {
            if self.id_kind() == IdKind::Int {
                return coder.decode(text).map(Id::Int);
            }
        }
        self.stored_id(text)
    }
}

pub(crate) use field::thumbnail;
pub(crate) use public_page::public_address;
