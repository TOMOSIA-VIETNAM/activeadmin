//! What each kind of field can do, in one place.
//!
//! These are the questions the rest of the crate asks of a kind. Each is an
//! exhaustive `match`, so a new `Kind` doesn't compile until it has been
//! decided here, rather than being left out of some list elsewhere. (How a kind
//! is filtered is decided the same way, in `list/filter.rs`.)

use super::Kind;

/// How a value holds the ids of other records, which `obfuscate_ids` has to
/// hide on the way out and read on the way in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum HoldsIds {
    None,
    /// The value is an id.
    One,
    /// The value is a list of ids.
    Many,
    /// `{ "type": ..., "id": ... }`.
    Typed,
    /// Its items have fields of their own, which may.
    InItems,
}

impl Kind {
    pub(crate) fn holds_ids(self) -> HoldsIds {
        match self {
            Kind::BelongsTo | Kind::RecordLink => HoldsIds::One,
            Kind::ManyToMany => HoldsIds::Many,
            Kind::BelongsToAny => HoldsIds::Typed,
            Kind::Repeater | Kind::Blocks => HoldsIds::InItems,
            Kind::Text
            | Kind::Textarea
            | Kind::Email
            | Kind::Gravatar
            | Kind::Number
            | Kind::Money
            | Kind::Boolean
            | Kind::Select
            | Kind::Date
            | Kind::Time
            | Kind::Datetime
            | Kind::Tags
            | Kind::MultiSelect
            | Kind::Code
            | Kind::Markdown
            | Kind::RichText
            | Kind::File
            | Kind::Files
            | Kind::Color
            | Kind::Country
            | Kind::BooleanGroup
            | Kind::CheckboxList
            | Kind::Computed
            | Kind::Password
            | Kind::Json
            | Kind::KeyValue
            | Kind::Block
            | Kind::Aggregate
            | Kind::Stamp
            | Kind::Preview
            | Kind::Status
            | Kind::Range
            | Kind::Stars
            | Kind::ExternalImage
            | Kind::Heading
            | Kind::Hidden
            | Kind::Location
            | Kind::Area
            | Kind::Array => HoldsIds::None,
        }
    }

    /// A scalar that the form can clear with a submitted string.
    pub(crate) fn allows_null_values(self) -> bool {
        match self {
            Kind::Text
            | Kind::Textarea
            | Kind::Email
            | Kind::Gravatar
            | Kind::Code
            | Kind::Markdown
            | Kind::Number
            | Kind::Select
            | Kind::Status
            | Kind::Country => true,
            Kind::Money
            | Kind::Boolean
            | Kind::Datetime
            | Kind::Stamp
            | Kind::Color
            | Kind::BelongsTo
            | Kind::Computed
            | Kind::Preview
            | Kind::Date
            | Kind::Time
            | Kind::Tags
            | Kind::Password
            | Kind::Json
            | Kind::ManyToMany
            | Kind::File
            | Kind::Files
            | Kind::MultiSelect
            | Kind::RichText
            | Kind::KeyValue
            | Kind::Repeater
            | Kind::Blocks
            | Kind::Block
            | Kind::Aggregate
            | Kind::Range
            | Kind::Stars
            | Kind::ExternalImage
            | Kind::BooleanGroup
            | Kind::CheckboxList
            | Kind::Heading
            | Kind::Hidden
            | Kind::RecordLink
            | Kind::Location
            | Kind::Area
            | Kind::Array
            | Kind::BelongsToAny => false,
        }
    }

    /// Renders a single text value that can be copied from the page.
    pub(crate) fn can_be_copied(self) -> bool {
        match self {
            Kind::Text
            | Kind::Textarea
            | Kind::Number
            | Kind::Money
            | Kind::BelongsTo
            | Kind::Select
            | Kind::Datetime
            | Kind::Color
            | Kind::Date
            | Kind::Time
            | Kind::Email
            | Kind::Gravatar
            | Kind::Status
            | Kind::Range
            | Kind::Aggregate
            | Kind::Stars
            | Kind::Country => true,
            Kind::Boolean
            | Kind::Stamp
            | Kind::Computed
            | Kind::Preview
            | Kind::Tags
            | Kind::Password
            | Kind::Json
            | Kind::ManyToMany
            | Kind::File
            | Kind::Files
            | Kind::MultiSelect
            | Kind::RichText
            | Kind::Code
            | Kind::Markdown
            | Kind::KeyValue
            | Kind::Repeater
            | Kind::Blocks
            | Kind::Block
            | Kind::ExternalImage
            | Kind::BooleanGroup
            | Kind::CheckboxList
            | Kind::Heading
            | Kind::Hidden
            | Kind::RecordLink
            | Kind::Location
            | Kind::Area
            | Kind::Array
            | Kind::BelongsToAny => false,
        }
    }

    /// A length or a pattern can be asked of it: text a person writes.
    pub(crate) fn takes_text_rules(self) -> bool {
        match self {
            Kind::Text
            | Kind::Textarea
            | Kind::Code
            | Kind::Markdown
            | Kind::Email
            | Kind::Gravatar
            | Kind::Password
            | Kind::ExternalImage => true,
            Kind::Stars
            | Kind::Number
            | Kind::Money
            | Kind::Boolean
            | Kind::Select
            | Kind::MultiSelect
            | Kind::Datetime
            | Kind::BelongsTo
            | Kind::Computed
            | Kind::Date
            | Kind::Time
            | Kind::Tags
            | Kind::Json
            | Kind::ManyToMany
            | Kind::File
            | Kind::Files
            | Kind::RichText
            | Kind::KeyValue
            | Kind::Repeater
            | Kind::Blocks
            | Kind::Block
            | Kind::Aggregate
            | Kind::Stamp
            | Kind::Color
            | Kind::Preview
            | Kind::Status
            | Kind::Range
            | Kind::Country
            | Kind::BooleanGroup
            | Kind::CheckboxList
            | Kind::Heading
            | Kind::Hidden
            | Kind::RecordLink
            | Kind::Location
            | Kind::Area
            | Kind::Array
            | Kind::BelongsToAny => false,
        }
    }

    /// Left blank it is the empty text, where its column can't hold nothing.
    pub(crate) fn blank_is_empty_text(self) -> bool {
        match self {
            Kind::Text
            | Kind::Textarea
            | Kind::Code
            | Kind::Markdown
            | Kind::Email
            | Kind::Gravatar
            | Kind::RichText
            | Kind::Color
            | Kind::ExternalImage => true,
            Kind::Number
            | Kind::Money
            | Kind::Boolean
            | Kind::Select
            | Kind::MultiSelect
            | Kind::Datetime
            | Kind::BelongsTo
            | Kind::Computed
            | Kind::Date
            | Kind::Time
            | Kind::Tags
            | Kind::Password
            | Kind::Json
            | Kind::ManyToMany
            | Kind::File
            | Kind::Files
            | Kind::KeyValue
            | Kind::Repeater
            | Kind::Blocks
            | Kind::Block
            | Kind::Aggregate
            | Kind::Stamp
            | Kind::Preview
            | Kind::Status
            | Kind::Range
            | Kind::Stars
            | Kind::Country
            | Kind::BooleanGroup
            | Kind::CheckboxList
            | Kind::Heading
            | Kind::Hidden
            | Kind::RecordLink
            | Kind::Location
            | Kind::Area
            | Kind::Array
            | Kind::BelongsToAny => false,
        }
    }

    /// Two records can be told apart by it, so it can be `unique`.
    pub(crate) fn can_be_unique(self) -> bool {
        match self {
            Kind::Text
            | Kind::Textarea
            | Kind::Email
            | Kind::Gravatar
            | Kind::Number
            | Kind::Money
            | Kind::Select
            | Kind::Date
            | Kind::Time
            | Kind::BelongsTo
            | Kind::ExternalImage
            | Kind::Country => true,
            Kind::Boolean
            | Kind::MultiSelect
            | Kind::Datetime
            | Kind::Computed
            | Kind::Tags
            | Kind::Code
            | Kind::Markdown
            | Kind::Password
            | Kind::Json
            | Kind::ManyToMany
            | Kind::File
            | Kind::Files
            | Kind::RichText
            | Kind::KeyValue
            | Kind::Repeater
            | Kind::Blocks
            | Kind::Block
            | Kind::Aggregate
            | Kind::Stamp
            | Kind::Color
            | Kind::Preview
            | Kind::Status
            | Kind::Range
            | Kind::Stars
            | Kind::BooleanGroup
            | Kind::CheckboxList
            | Kind::Heading
            | Kind::Hidden
            | Kind::RecordLink
            | Kind::Location
            | Kind::Area
            | Kind::Array
            | Kind::BelongsToAny => false,
        }
    }

    /// It can be edited in a table cell. The rest are edited on the form: they
    /// need room, or have more than one part, or aren't a value to type.
    pub(crate) fn edits_inline(self) -> bool {
        match self {
            Kind::Text
            | Kind::Email
            | Kind::Gravatar
            | Kind::Number
            | Kind::Money
            | Kind::Boolean
            | Kind::Select
            | Kind::Datetime
            | Kind::BelongsTo
            | Kind::Date
            | Kind::Time
            | Kind::Tags => true,
            Kind::Computed
            | Kind::Aggregate
            | Kind::Password
            | Kind::File
            | Kind::Files
            | Kind::MultiSelect
            | Kind::Textarea
            | Kind::Code
            | Kind::Markdown
            | Kind::KeyValue
            | Kind::Repeater
            | Kind::Blocks
            | Kind::Block
            | Kind::Json
            | Kind::RichText
            | Kind::ManyToMany
            | Kind::Stamp
            | Kind::Color
            | Kind::Preview
            | Kind::Status
            | Kind::Range
            | Kind::Stars
            | Kind::ExternalImage
            | Kind::Country
            | Kind::BooleanGroup
            | Kind::CheckboxList
            | Kind::Heading
            | Kind::Hidden
            | Kind::RecordLink
            | Kind::Location
            | Kind::Area
            | Kind::Array
            | Kind::BelongsToAny => false,
        }
    }

    /// The panel's search can look inside it. A password's would give away
    /// its hash, and structured text has no meaning to a substring.
    pub(crate) fn can_be_searched(self) -> bool {
        match self {
            Kind::Password
            | Kind::Json
            | Kind::KeyValue
            | Kind::Repeater
            | Kind::Blocks
            | Kind::Block
            | Kind::Stamp
            | Kind::Range
            | Kind::Preview
            | Kind::Stars
            | Kind::BooleanGroup
            | Kind::CheckboxList
            | Kind::Heading
            | Kind::Hidden
            | Kind::RecordLink
            | Kind::Location
            | Kind::Area
            | Kind::Array
            | Kind::BelongsToAny => false,
            Kind::Text
            | Kind::Textarea
            | Kind::Email
            | Kind::Gravatar
            | Kind::Number
            | Kind::Money
            | Kind::Boolean
            | Kind::Select
            | Kind::MultiSelect
            | Kind::Datetime
            | Kind::BelongsTo
            | Kind::Computed
            | Kind::Date
            | Kind::Time
            | Kind::Tags
            | Kind::ManyToMany
            | Kind::File
            | Kind::Files
            | Kind::RichText
            | Kind::Code
            | Kind::Markdown
            | Kind::Aggregate
            | Kind::Color
            | Kind::Status
            | Kind::ExternalImage
            | Kind::Country => true,
        }
    }

    /// Its column holds JSON, whatever the value looks like to the user.
    pub(crate) fn is_stored_as_json(self) -> bool {
        match self {
            Kind::Tags
            | Kind::Files
            | Kind::MultiSelect
            | Kind::Repeater
            | Kind::Blocks
            | Kind::Range
            | Kind::BooleanGroup
            | Kind::CheckboxList
            | Kind::Area
            | Kind::Array => true,
            Kind::Text
            | Kind::Textarea
            | Kind::Email
            | Kind::Gravatar
            | Kind::Number
            | Kind::Money
            | Kind::Boolean
            | Kind::Select
            | Kind::Datetime
            | Kind::BelongsTo
            | Kind::Computed
            | Kind::Date
            | Kind::Time
            | Kind::Password
            | Kind::Json
            | Kind::ManyToMany
            | Kind::File
            | Kind::RichText
            | Kind::Code
            | Kind::Markdown
            | Kind::KeyValue
            | Kind::Block
            | Kind::Aggregate
            | Kind::Stamp
            | Kind::Color
            | Kind::Preview
            | Kind::Status
            | Kind::Stars
            | Kind::ExternalImage
            | Kind::Country
            | Kind::Heading
            | Kind::Hidden
            | Kind::RecordLink
            | Kind::Location
            | Kind::BelongsToAny => false,
        }
    }

    /// It can be a field of an item of a repeater: it takes a value of its own
    /// and needs no column of its own.
    pub(crate) fn can_be_in_an_item(self) -> bool {
        match self {
            Kind::Text
            | Kind::Textarea
            | Kind::Email
            | Kind::Gravatar
            | Kind::Number
            | Kind::Money
            | Kind::Boolean
            | Kind::Select
            | Kind::BelongsTo
            | Kind::Date
            | Kind::Time
            | Kind::Datetime
            | Kind::Tags
            | Kind::MultiSelect
            | Kind::Code
            | Kind::Markdown
            | Kind::RichText
            | Kind::File
            | Kind::Files
            | Kind::Repeater
            | Kind::Blocks
            | Kind::Color
            | Kind::Country
            | Kind::BooleanGroup
            | Kind::CheckboxList => true,
            Kind::Computed
            | Kind::Password
            | Kind::Json
            | Kind::ManyToMany
            | Kind::KeyValue
            | Kind::Block
            | Kind::Aggregate
            | Kind::Stamp
            | Kind::Preview
            | Kind::Status
            | Kind::Range
            | Kind::Stars
            | Kind::ExternalImage
            | Kind::Heading
            | Kind::Hidden
            | Kind::RecordLink
            | Kind::Location
            | Kind::Area
            | Kind::Array
            | Kind::BelongsToAny => false,
        }
    }
}
