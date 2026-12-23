//! CRUD on the rows of a resource: [`list`] reads many, [`show`] reads one and
//! shapes rows, [`write`] changes them.

mod list;
mod nested_record;
mod routes;
mod show;
mod tree;
mod write;

pub(super) use list::{
    distribution, facets, fetch_page, list, list_query, nested_rows, prepare_query, related,
    related_distribution, related_facets, related_one, related_owner, Fetched,
};
pub(super) use nested_record::{show_nested, update_nested};
pub(super) use routes::destinations;
pub(super) use show::{
    add_labels, expansion, find_record, present, preview, project, readable, show, single, tab,
};
pub(super) use tree::{level, move_node};
pub(super) use write::{
    check_step, create, derive_field, field_action, modify, options, remove, reorder, replace,
    restore, saved,
};
