//! CRUD on the rows of a resource: [`list`] reads many, [`show`] reads one and
//! shapes rows, [`write`] changes them.

mod destinations;
mod list;
mod nested_record;
mod show;
mod tree;
mod write;

use super::AppState;
use axum::{routing, Router};
pub(super) use destinations::destinations;
pub(super) use list::{
    distribution, facets, fetch_page, list, list_query, nested_rows, prepare_query, related,
    related_distribution, related_facets, related_one, related_owner, Fetched,
};
pub(super) use nested_record::{show_nested, update_nested};
pub(super) use show::{
    add_labels, expansion, present, preview, project, readable, show, single, tab,
};
pub(super) use tree::{level, move_node};
pub(super) use write::{
    check_step, create, derive_field, field_action, modify, options, remove, reorder, replace,
    restore, saved,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/resources/{name}", routing::get(list).post(create))
        .route("/resources/{name}/single", routing::get(single))
        .route("/resources/{name}/steps/{step}", routing::post(check_step))
        .route("/resources/{name}/options/{field}", routing::get(options))
        .route(
            "/resources/{name}/derive/{field}",
            routing::post(derive_field),
        )
        .route(
            "/resources/{name}/fields/{field}/action",
            routing::post(field_action),
        )
        .route(
            "/resources/{name}/summary/{field}",
            routing::get(distribution),
        )
        .route("/resources/{name}/facets", routing::get(facets))
        .route("/resources/{name}/{id}/restore", routing::post(restore))
        .route(
            "/resources/{name}/{id}/has_one/{child}/{key}",
            routing::get(related_one),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}",
            routing::get(related),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/nested",
            routing::get(nested_rows),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/summary/{field}",
            routing::get(related_distribution),
        )
        .route(
            "/resources/{name}/{id}/has_many/{child}/{key}/facets",
            routing::get(related_facets),
        )
        .route("/resources/{name}/{id}/preview", routing::get(preview))
        .route("/resources/{name}/{id}/expansion", routing::get(expansion))
        .route("/resources/{name}/{id}/tabs/{index}", routing::get(tab))
        .route("/resources/{name}/reorder", routing::post(reorder))
        .route("/resources/{name}/tree", routing::get(level))
        .route("/resources/{name}/{id}/move", routing::post(move_node))
        .route(
            "/resources/{parent}/{owner}/children/{child}/{id}",
            routing::get(show_nested)
                .put(update_nested)
                .patch(update_nested),
        )
        .route(
            "/resources/{name}/{id}",
            routing::get(show).put(replace).patch(modify).delete(remove),
        )
}
