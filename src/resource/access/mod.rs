//! What each user may do: with a resource, with its rows and records, with
//! its fields.

mod condition;
mod fields;
mod files;
mod permission;
mod policy;
mod record;
mod roles;
mod rows;

pub(super) use condition::When;
pub(crate) use fields::Gate;
pub use files::FileAction;
pub(super) use files::FileRule;
pub(crate) use permission::both;
pub use permission::Action;
use permission::Rule;
use policy::FieldRule;
pub use policy::Policy;
use record::RecordRule;
pub(crate) use roles::{Role, Roles, TABLE as ROLE_TABLE};
use rows::RowRule;
pub use rows::Rows;

/// The rules of one resource.
#[derive(Clone, Default)]
pub(super) struct Rules {
    /// Set by [`Resource::authorize`](super::Resource::authorize); `None`
    /// allows everything.
    pub(super) resource: Option<Rule>,
    /// Set by [`Resource::authorize_record`](super::Resource::authorize_record).
    record: Option<RecordRule>,
    /// Set by [`Resource::rows`](super::Resource::rows); empty means every row.
    pub(super) rows: Vec<RowRule>,
    /// What policies say of fields, until `mount` puts it on them.
    fields: Vec<FieldRule>,
}
