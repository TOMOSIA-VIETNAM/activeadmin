//! One column of a resource: its kind, how its values are checked, and what
//! some kinds need besides.

mod accept;
mod affix_action;
mod alias;
pub mod area;
pub mod array;
mod avatar;
mod bar;
mod checkbox_group;
mod code;
mod color;
mod column_look;
mod columns;
mod computed;
mod constraints;
pub use affix_action::FieldActionContext;
mod copyable;
mod country;
mod date_picker;
mod datetime;
mod declarations;
mod field_options;
pub use date_picker::DatePickerOptions;
mod derive;
mod external_image;
mod format;
mod heading;
mod location;
pub use location::LocationStorage;
pub mod blocks;
pub mod hidden;
mod hints;
mod image_editor;
mod kept_items;
pub mod key_value;
mod kind;
pub use kind::HoldsIds;
mod layout;
mod look;
mod money;
mod multiselect;
mod null_values;
mod password;
pub mod picture;
mod preview;
mod radio;
mod record_link;
pub mod reference;
pub mod repeater;
pub use blocks::Block;
pub mod rich_text;
mod rules;
mod slider;
mod sort_expression;
mod source;
pub mod thumbnail;
pub use sort_expression::FieldOrder;
mod stamp;
mod stars;
mod status;
mod tags;
mod tally;
mod through;
mod time;
mod tone;
mod translations;
mod upload;
mod validation;

pub use accept::MAX_BYTES;
pub use checkbox_group::CheckboxOption;
pub use code::Language;
pub use column_look::Align;
pub use datetime::utc;
pub use format::View;
pub use layout::Width;
pub use look::Protocol;
pub use tally::Tally;
pub use through::Through;
pub use time::{time_bound, time_of_day};
pub use tone::Tone;
pub use upload::safe_name;
pub(super) use validation::is_date;
pub use validation::{validate_input, validate_labelled, Write};

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use crate::resource::{
    access::{Gate, When},
    relations::ChoiceRule,
    Link,
};
use computed::Computer;
use constraints::Constraints;
pub use constraints::Unique;
use format::{Formats, Parser};
use password::Hasher;
use rules::Rules;
pub use source::Source;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Kind {
    Text,
    Textarea,
    Number,
    /// [`Field::money`].
    Money,
    Boolean,
    Select,
    Datetime,
    /// [`Field::boolean_timestamp`].
    Stamp,
    /// [`Field::color_picker`].
    Color,
    BelongsTo,
    Computed,
    /// [`Field::preview`].
    Preview,
    Date,
    /// [`Field::time`].
    Time,
    /// [`Field::tags`].
    Tags,
    Email,
    Password,
    Json,
    ManyToMany,
    File,
    /// [`Field::files`].
    Files,
    /// A [`Field::select`] made [`multiple`](Field::multiple).
    MultiSelect,
    RichText,
    /// [`Field::code`].
    Code,
    /// [`Field::markdown`].
    Markdown,
    /// [`Field::key_value`].
    KeyValue,
    /// [`Field::repeater`].
    Repeater,
    /// [`Field::blocks`].
    Blocks,
    /// One type of block of [`Field::blocks`]; never a field of a resource.
    Block,
    /// [`Field::count`] or [`Field::sum`].
    Aggregate,
    /// [`Field::status`].
    Status,
    /// [`Field::slider_range`].
    Range,
    /// A whole-star rating.
    Stars,
    /// An image loaded by the browser from a URL.
    ExternalImage,
    /// An avatar looked up from an email address.
    Gravatar,
    /// An ISO 3166-1 alpha-2 country or territory.
    Country,
    /// Named booleans in a JSON object.
    BooleanGroup,
    /// Checked option keys in a JSON array.
    CheckboxList,
    /// A heading in the panel layout.
    Heading,
    /// A scalar value submitted by a hidden form input.
    Hidden,
    /// A link to a computed target record.
    RecordLink,
    /// Latitude and longitude.
    Location,
    /// A GeoJSON polygon or multipolygon.
    Area,
    /// A table made from an array of JSON records.
    Array,
    /// A reference to one of several resources.
    BelongsToAny,
}

#[derive(Clone, Debug, Serialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
    /// The heading it's listed under, if any. Those of a group are together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

impl Choice {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            group: None,
        }
    }
}

/// Where a `belongs_to` field points.
#[derive(Clone, Debug, Serialize)]
pub struct Target {
    /// Name of the other resource.
    pub resource: String,
    /// Its column to show instead of the id.
    pub display: String,
}

/// One column of a resource, and how the panel shows it.
#[derive(Clone, Debug, Serialize)]
pub struct Field {
    pub key: String,
    pub label: String,
    #[serde(skip)]
    pub discovered: bool,
    pub kind: Kind,
    pub options: Vec<Choice>,
    /// Set by [`Field::radio`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub radio: bool,
    /// Set by [`Field::select_from`].
    #[serde(
        rename = "dynamic",
        skip_serializing_if = "Option::is_none",
        serialize_with = "source::as_flag"
    )]
    pub source: Option<source::Source>,
    /// Set by [`Field::depends_on`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derivation: Option<derive::Derivation>,
    /// Set by [`Field::suffix_action`].
    #[serde(rename = "field_action", skip_serializing_if = "Option::is_none")]
    pub affix_action: Option<affix_action::AffixAction>,
    /// Set by [`Field::translatable`]: the languages, the first the default.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub translations: Vec<String>,
    /// Set by [`Field::color`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub tones: BTreeMap<String, Tone>,
    /// Set by [`Field::loading`], [`Field::success`], [`Field::failed`] and
    /// [`Field::neutral`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub states: status::States,
    /// Set by [`Field::suggestions`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<String>,
    /// Set by [`Field::only_suggestions`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub only_suggestions: bool,
    /// Set by [`Field::currency`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Set by [`Field::currency_in`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency_in: Option<String>,
    /// Decimal places of each currency it may be in, filled in by `mount`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub decimals: BTreeMap<String, u32>,
    pub target: Option<Target>,
    pub required: bool,
    /// Set by [`Field::optional`], so `required` isn't inferred.
    #[serde(skip)]
    pub optional: bool,
    pub readonly: bool,
    /// Set by [`Field::no_defaults`].
    #[serde(skip)]
    pub no_defaults: bool,
    /// `editable` on a kind that doesn't take it.
    #[serde(skip)]
    pub misused_editable: bool,
    /// `multiple` on a field that doesn't take it.
    #[serde(skip)]
    pub misused_multiple: bool,
    /// Set by [`Field::toggle`] and its neighbours.
    #[serde(flatten)]
    pub look: look::Look,
    pub sortable: bool,
    pub searchable: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub searchable_individually: bool,
    pub filterable: bool,
    /// Set by [`Field::filterable_many`].
    pub filter_many: bool,
    /// Set by [`Field::filter_default`].
    pub filter_default: Option<String>,
    /// Set by [`Field::filter_shown_when`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter_when: Option<crate::resource::list::FilterWhen>,
    pub on_index: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading_html: Option<String>,
    #[serde(skip)]
    pub hidden_value: Option<hidden::HiddenValue>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub open_in_new_tab: bool,
    #[serde(skip)]
    pub coordinates_in: Option<(String, String)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub static_map_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area_tiles: Option<area::Tiles>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub array: Option<array::ArrayTable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<reference::Reference>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_picker: Option<DatePickerOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub select_blank: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub select_blank_label: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub select_display_value: bool,
    #[serde(skip)]
    pub model_enum: Option<field_options::ModelEnum>,
    #[serde(skip)]
    pub boolean_mapping: field_options::BooleanMapping,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub nil_as_indeterminate: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub as_html: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stars_max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index_class: Option<String>,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub index_data: std::collections::BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub summaries: Vec<crate::Summary>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub summarizable: bool,
    /// Set by [`Field::facets`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub facets: bool,
    #[serde(skip)]
    pub on_preview: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub copyable: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub link_to_record: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub can_create: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_order: Option<FieldOrder>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible_from: Option<super::Breakpoint>,
    /// Set by [`Field::toggleable`]: each user may hide the column.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub toggleable: bool,
    /// Set by [`Field::hidden_by_default`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden_by_default: bool,
    pub on_show: bool,
    pub on_form: bool,
    /// Set by [`Field::inline_editable`].
    pub inline_editable: bool,
    /// A hint under the input.
    pub help: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub null_values: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help_html: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_help: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub autofocus: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autocomplete: Option<String>,
    /// Greyed-out text in an empty input.
    pub placeholder: Option<String>,
    /// The value a new record starts with.
    pub default: Option<Value>,
    #[serde(skip)]
    pub compute: Option<Computer>,
    #[serde(skip)]
    pub hasher: Option<Hasher>,
    /// Set by [`Field::virtual_input`].
    pub virtual_input: bool,
    #[serde(skip)]
    pub rules: Rules,
    #[serde(skip)]
    pub constraints: Constraints,
    #[serde(skip)]
    pub link: Option<Link>,
    #[serde(skip)]
    pub link_hooks: crate::resource::relations::LinkHooks,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub association_table: bool,
    /// Set by [`Field::dual_list`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dual_list: bool,
    #[serde(skip)]
    pub pivot_fields: Vec<Field>,
    /// Set by [`Field::count`] and [`Field::sum`].
    #[serde(skip)]
    pub tally: Option<Tally>,
    /// Set by [`Field::through`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub through: Option<Through>,
    /// Set by [`Field::for_column`]: the column it shows, if not its own.
    #[serde(skip)]
    pub column: Option<String>,
    /// Which of the resource's panels or tabs it's in.
    pub section: Option<usize>,
    /// Index into the resource's field cards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<usize>,
    /// Set by [`Field::component`].
    pub component: Option<String>,
    #[serde(skip)]
    pub registered_component: bool,
    /// Set by [`Field::pictures`].
    pub pictures: bool,
    #[serde(skip)]
    pub picture_base: Option<std::sync::Arc<str>>,
    /// Set by [`Field::accept`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accept: Option<Vec<String>>,
    /// Set by [`Field::max_size`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_size: Option<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub direct_upload: bool,
    /// Set by [`Field::image_editor`] and [`Field::aspect_ratio`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub image_editor: bool,
    /// Set by [`Field::aspect_ratio`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aspect_ratio: Option<String>,
    /// Set by [`Field::focal_point`]: the column.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focal_point: Option<String>,
    /// The file field whose focal point this one holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focal_of: Option<String>,
    /// Set by [`Field::choices_where`].
    #[serde(skip)]
    pub choices: Option<ChoiceRule>,
    /// Set by [`Field::parse`].
    #[serde(skip)]
    pub parser: Option<Parser>,
    /// Set by [`Field::format`] and [`Field::format_on`].
    #[serde(skip)]
    pub formats: Formats,
    /// Set by [`Field::readonly_on_edit`].
    #[serde(skip)]
    pub lock_on_edit: bool,
    /// Set by [`Field::readonly_when`].
    #[serde(skip)]
    pub lock_when: Option<When>,
    /// Set by [`Field::visible_when`].
    #[serde(skip)]
    pub show_when: Option<When>,
    /// Set by [`Field::hide_if_blank`].
    #[serde(skip)]
    pub hide_if_blank: bool,
    /// Set by [`Field::visible_if`].
    #[serde(skip)]
    pub see: Option<Gate>,
    /// Set by [`Field::editable_if`].
    #[serde(skip)]
    pub edit: Option<Gate>,
    /// Set by [`Field::authorize_files`].
    #[serde(skip)]
    pub file_rule: Option<crate::resource::access::FileRule>,
    /// What `file_rule` refuses the user this field was prepared for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub denied_files: Vec<crate::resource::FileAction>,
}

impl Field {
    pub(super) fn new(key: &str, kind: Kind) -> Self {
        Self {
            key: key.to_string(),
            discovered: false,
            label: humanize(key),
            kind,
            options: Vec::new(),
            radio: false,
            source: None,
            depends_on: Vec::new(),
            derivation: None,
            affix_action: None,
            tones: BTreeMap::new(),
            states: BTreeMap::new(),
            suggestions: Vec::new(),
            only_suggestions: false,
            currency: None,
            currency_in: None,
            decimals: BTreeMap::new(),
            target: None,
            required: false,
            optional: false,
            readonly: false,
            no_defaults: false,
            misused_editable: false,
            misused_multiple: false,
            look: look::Look::default(),
            sortable: false,
            searchable: false,
            searchable_individually: false,
            filterable: false,
            filter_many: false,
            filter_default: None,
            filter_when: None,
            on_index: true,
            heading_html: None,
            hidden_value: None,
            open_in_new_tab: false,
            coordinates_in: None,
            static_map_url: None,
            area_tiles: None,
            array: None,
            reference: None,
            date_picker: None,
            date_format: None,
            select_blank: None,
            select_blank_label: None,
            select_display_value: false,
            model_enum: None,
            boolean_mapping: field_options::BooleanMapping::default(),
            nil_as_indeterminate: false,
            as_html: false,
            stars_max: None,
            align: None,
            index_class: None,
            index_data: std::collections::BTreeMap::new(),
            summaries: Vec::new(),
            summarizable: false,
            facets: false,
            on_preview: false,
            copyable: false,
            link_to_record: false,
            can_create: false,
            field_order: None,
            visible_from: None,
            toggleable: false,
            hidden_by_default: false,
            on_show: true,
            on_form: true,
            inline_editable: false,
            help: None,
            null_values: None,
            help_html: None,
            tooltip: None,
            label_help: None,
            autofocus: false,
            autocomplete: None,
            placeholder: None,
            default: None,
            compute: None,
            hasher: None,
            virtual_input: false,
            translations: Vec::new(),
            rules: Rules::default(),
            constraints: Constraints::default(),
            link: None,
            link_hooks: Default::default(),
            association_table: false,
            dual_list: false,
            pivot_fields: Vec::new(),
            tally: None,
            through: None,
            column: None,
            section: None,
            card: None,
            component: None,
            registered_component: false,
            pictures: false,
            picture_base: None,
            accept: None,
            max_size: None,
            direct_upload: false,
            image_editor: false,
            aspect_ratio: None,
            focal_point: None,
            focal_of: None,
            choices: None,
            parser: None,
            formats: Formats::default(),
            lock_on_edit: false,
            lock_when: None,
            show_when: None,
            hide_if_blank: false,
            see: None,
            edit: None,
            file_rule: None,
            denied_files: Vec::new(),
        }
    }

    pub fn text(key: &str) -> Self {
        Self::new(key, Kind::Text)
    }

    /// Long text. Hidden from the table.
    pub fn textarea(key: &str) -> Self {
        Self::new(key, Kind::Textarea).hide_on_index()
    }

    /// Text written in Markdown, typed with a preview next to it and shown as
    /// formatted text on the record's page. Stored as the Markdown typed, and
    /// hidden from the table.
    ///
    /// The interface turns it into HTML and cleans that, so scripts and event
    /// handlers in it do nothing. The CSV and history show the Markdown.
    ///
    /// ```ignore
    /// Field::markdown("notes")
    /// ```
    pub fn markdown(key: &str) -> Self {
        Self::new(key, Kind::Markdown).hide_on_index()
    }

    pub fn number(key: &str) -> Self {
        Self::new(key, Kind::Number)
    }

    pub fn boolean(key: &str) -> Self {
        Self::new(key, Kind::Boolean)
    }

    /// A checkbox kept as the moment it was ticked, in a nullable timestamp
    /// column such as `published_at`: ticking writes the time, unticking
    /// writes nothing, and ticking again what is already ticked keeps its
    /// time.
    ///
    /// ```ignore
    /// Field::boolean_timestamp("published_at").label("Published")
    /// ```
    pub fn boolean_timestamp(key: &str) -> Self {
        Self::new(key, Kind::Stamp)
    }

    /// A fixed set of `(value, label)` choices.
    pub fn select(key: &str, options: &[(&str, &str)]) -> Self {
        let mut field = Self::new(key, Kind::Select);
        field.options = options
            .iter()
            .map(|(value, label)| Choice::new(*value, *label))
            .collect();
        field
    }

    /// A [`select`](Field::select) whose choices are listed under headings.
    /// Searching, filtering, validating and exporting go by the choices alone.
    ///
    /// ```ignore
    /// Field::select_grouped("city", &[
    ///     ("North", &[("hn", "Hanoi"), ("hp", "Haiphong")]),
    ///     ("South", &[("sg", "Saigon")]),
    /// ])
    /// ```
    ///
    /// Translate a heading with `resources.products.option_groups.city.North`.
    pub fn select_grouped(key: &str, groups: &[(&str, &[(&str, &str)])]) -> Self {
        let mut field = Self::new(key, Kind::Select);
        for (group, options) in groups {
            for (value, label) in *options {
                field.options.push(Choice {
                    group: Some((*group).to_string()),
                    ..Choice::new(*value, *label)
                });
            }
        }
        field
    }

    /// A timestamp. Read-only unless made [`editable`](Field::editable).
    pub fn datetime(key: &str) -> Self {
        Self::new(key, Kind::Datetime).readonly()
    }

    /// A day without a time, as `2026-01-31`.
    pub fn date(key: &str) -> Self {
        Self::new(key, Kind::Date)
    }

    /// Text that must look like an email address.
    pub fn email(key: &str) -> Self {
        Self::new(key, Kind::Email)
    }

    /// Any JSON, edited as text. Hidden from the table.
    pub fn json(key: &str) -> Self {
        Self::new(key, Kind::Json).hide_on_index()
    }

    /// A foreign key: `key` holds the id of a row in `resource`, shown by its
    /// `display` column.
    ///
    /// ```ignore
    /// Field::belongs_to("category_id", "categories", "name")
    /// ```
    pub fn belongs_to(key: &str, resource: &str, display: &str) -> Self {
        let mut field = Self::new(key, Kind::BelongsTo);
        field.target = Some(Target {
            resource: resource.to_string(),
            display: display.to_string(),
        });
        field
    }

    /// Open the target resource's New form from a belongs-to dropdown.
    /// The user still needs permission to create records on the target.
    #[must_use]
    pub fn can_create(mut self) -> Self {
        self.can_create = true;
        self
    }

    /// The column it is for.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// What it holds, and so how the panel shows it.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Replace the label made from the column name.
    #[must_use]
    pub fn label(mut self, label: &str) -> Self {
        self.label = label.to_string();
        self
    }

    /// Must be filled in. Already the case for `NOT NULL` columns.
    #[must_use]
    pub fn required(mut self) -> Self {
        self.required = true;
        self.optional = false;
        self
    }

    /// May be left blank even though the column is `NOT NULL`. Text is then
    /// saved as an empty string.
    #[must_use]
    pub fn optional(mut self) -> Self {
        self.required = false;
        self.optional = true;
        self
    }

    #[must_use]
    pub fn readonly(mut self) -> Self {
        self.readonly = true;
        self
    }

    /// Skip what [`ActiveAdmin::field_defaults`](crate::ActiveAdmin::field_defaults) sets, keeping only what is
    /// declared on this field.
    #[must_use]
    pub fn no_defaults(mut self) -> Self {
        self.no_defaults = true;
        self
    }

    #[must_use]
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    /// Include this field in the search box. A text column is matched as it is
    /// stored. A `belongs_to` is matched by its display column, among the
    /// records the user may read.
    #[must_use]
    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    /// Let the list be narrowed to any of several options of a `select`, or
    /// records of a `belongs_to`: `f.status=draft,published`, `f.category_id=1,2`.
    /// Implies [`filterable`](Field::filterable). An option's value can't hold a `,`.
    #[must_use]
    pub fn filterable_many(mut self) -> Self {
        self.filterable = true;
        self.filter_many = true;
        self
    }

    /// Show this field's filter only while another filter, a column's or a
    /// [`CustomFilter`](crate::CustomFilter), is set to one of `values`. As for
    /// [`CustomFilter::shown_when`](crate::CustomFilter::shown_when): otherwise
    /// it isn't drawn, its value is forgotten, and a request that sets it is
    /// refused. Implies [`filterable`](Field::filterable).
    #[must_use]
    pub fn filter_shown_when(mut self, key: &str, values: &[&str]) -> Self {
        self.filterable = true;
        self.filter_when = Some(crate::resource::list::FilterWhen::new(key, values));
        self
    }

    /// What this field's filter is set to when the list opens, written as in
    /// the URL: `"draft"`, `"true"`, or `"draft,published"` for one that takes
    /// several. The interface sets it; a request to the API without the filter
    /// still gets every row, as does the trash. Not for ranges.
    #[must_use]
    pub fn filter_default(mut self, value: &str) -> Self {
        self.filter_default = Some(value.to_string());
        self
    }

    /// Show a search input for this list column. Its query is independent
    /// of the resource's shared search input.
    #[must_use]
    pub fn searchable_individually(mut self) -> Self {
        self.searchable_individually = true;
        self
    }

    /// Let the list be narrowed by this field: to one value of a `select`,
    /// `boolean` or `belongs_to`, or to a range of a `number`, `date` or
    /// `datetime`.
    #[must_use]
    pub fn filterable(mut self) -> Self {
        self.filterable = true;
        self
    }

    #[must_use]
    pub fn hide_on_index(mut self) -> Self {
        self.on_index = false;
        self
    }

    /// Link this field's list value to the record that contains it.
    #[must_use]
    pub fn link_to_record(mut self) -> Self {
        self.link_to_record = true;
        self
    }

    /// Leave it off the record's own page.
    #[must_use]
    pub fn hide_on_show(mut self) -> Self {
        self.on_show = false;
        self
    }

    /// Leave it off the new and edit forms. The panel then never writes it,
    /// except for its [`Field::default`] on new records.
    #[must_use]
    pub fn hide_on_form(mut self) -> Self {
        self.on_form = false;
        self
    }

    /// Change it right in the list: click the cell, type, press Enter. A
    /// checkbox saves as soon as it's clicked. The record is saved as if
    /// edited by itself, so permissions, `rows`, validations, hooks and
    /// history all apply.
    ///
    /// ```ignore
    /// Field::boolean("active").inline_editable()
    /// ```
    #[must_use]
    pub fn inline_editable(mut self) -> Self {
        self.inline_editable = true;
        self
    }

    /// A hint shown under the input.
    #[must_use]
    pub fn help(mut self, text: &str) -> Self {
        self.help = Some(text.to_string());
        self.help_html = None;
        self
    }

    /// Greyed-out text shown while the input is empty.
    #[must_use]
    pub fn placeholder(mut self, text: &str) -> Self {
        self.placeholder = Some(text.to_string());
        self
    }

    /// What a new record starts with.
    ///
    /// ```ignore
    /// Field::boolean("active").default(true)
    /// ```
    #[must_use]
    pub fn default(mut self, value: impl Into<Value>) -> Self {
        self.default = Some(value.into());
        self
    }

    /// An input of the create and edit forms with no column behind it: "Send a
    /// welcome email", say. It's checked like any field, then handed to your
    /// hooks in `inputs` instead of being saved. It isn't in the list, on a
    /// record's page, in exports or in the history. A password is handed over
    /// as typed.
    ///
    /// ```ignore
    /// Field::boolean("send_welcome").virtual_input()
    /// ```
    #[must_use]
    pub fn virtual_input(mut self) -> Self {
        self.virtual_input = true;
        self.on_index = false;
        self.on_show = false;
        self
    }

    /// Why this can't be an input with no column, if it can't.
    pub fn bad_virtual(&self) -> Option<&'static str> {
        if !self.virtual_input {
            None
        } else if self.target.is_some()
            || matches!(self.kind, Kind::File | Kind::Files | Kind::RichText)
            || !self.stored_kind()
        {
            Some("its kind needs a column")
        } else if self.readonly || !self.on_form {
            Some("it isn't on the form, so there's nothing to type into")
        } else if self.sortable || self.searchable || self.filterable || self.inline_editable {
            Some("there's nothing in the list to sort, search, filter or edit")
        } else if self.constraints.unique.is_some() {
            Some("nothing is stored for it to be `unique` among")
        } else if self.on_index || self.on_show {
            Some("there's nothing to show")
        } else {
            None
        }
    }

    /// Draw it with your own JavaScript, registered under this name with
    /// `activeadmin.field(name, { show, edit })` in a [`ActiveAdmin::script`].
    /// The field's kind still decides what may be saved.
    ///
    /// ```ignore
    /// Field::number("rating").component("stars")
    /// ```
    ///
    /// [`ActiveAdmin::script`]: crate::ActiveAdmin::script
    #[must_use]
    pub fn component(mut self, name: &str) -> Self {
        self.component = Some(name.to_string());
        self.registered_component = false;
        self
    }

    /// Draw this field with a renderer installed by
    /// [`ActiveAdmin::register_field`](crate::ActiveAdmin::register_field).
    /// Mounting fails if that renderer hasn't been registered.
    #[must_use]
    pub fn registered_component(mut self, name: &str) -> Self {
        self.component = Some(name.to_string());
        self.registered_component = true;
        self
    }

    /// Whether the resource's own table has a column for it.
    pub fn stored(&self) -> bool {
        !self.virtual_input && self.stored_kind()
    }

    fn stored_kind(&self) -> bool {
        self.through.is_none()
            && self.column.is_none()
            && self.coordinates_in.is_none()
            && !(self.kind == Kind::Array && self.compute.is_some())
            && !matches!(
                self.kind,
                Kind::Computed
                    | Kind::ManyToMany
                    | Kind::Aggregate
                    | Kind::Preview
                    | Kind::Heading
                    | Kind::RecordLink
            )
    }

    /// Whether a submitted value may be saved.
    pub fn writable(&self) -> bool {
        !self.readonly && self.on_form && self.kind != Kind::Heading
    }
}

/// `created_at` -> `Created at`, `category_id` -> `Category`
fn humanize(key: &str) -> String {
    let spaced = key.strip_suffix("_id").unwrap_or(key).replace('_', " ");
    let mut chars = spaced.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_label_from_the_column_name() {
        assert_eq!(Field::datetime("created_at").label, "Created at");
        assert_eq!(Field::number("category_id").label, "Category");
        assert_eq!(Field::text("name").label("Title").label, "Title");
    }
}
