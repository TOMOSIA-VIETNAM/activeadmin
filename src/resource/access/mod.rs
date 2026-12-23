//! What each user may do: with a resource, with its rows and records, with
//! its fields.

mod condition;
mod fields;
mod files;
mod permission;
mod record;
mod roles;
mod rows;

pub(super) use condition::When;
pub(crate) use fields::Gate;
pub use files::FileAction;
pub(super) use files::FileRule;
pub(crate) use permission::both;
pub use permission::Action;
pub(super) use permission::Rule;
pub(super) use record::RecordRule;
pub(crate) use roles::{Role, Roles, TABLE as ROLE_TABLE};
pub(super) use rows::RowRule;
pub use rows::Rows;
