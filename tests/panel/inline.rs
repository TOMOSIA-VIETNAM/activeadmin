//! Changing one value right in the list. Saving is a `PATCH`, which other tests
//! cover; here it's what may be marked and what the interface is told.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::Router;

use crate::support::{app_with, context, products, tags_field};

fn with(field: Field) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products").field(field)
}

#[tokio::test]
async fn tells_the_interface_which_fields_to_edit_in_place() {
    let resource = with(Field::text("name").inline_editable()).field(Field::number("price"));
    let app = app_with(resource).await;
    let meta = app.get("/admin/api/meta").await.1;
    let fields = &meta["resources"][0]["fields"];
    assert_eq!(fields[0]["inline_editable"], true);
    assert_eq!(fields[1]["inline_editable"], false);
}

#[tokio::test]
async fn a_field_the_user_may_not_change_is_read_only_to_them() {
    let resource = with(
        Field::number("price")
            .inline_editable()
            .editable_if(|_, pid| async move { pid == "admin" }),
    );
    let app = app_with(resource).await;
    let meta = app.staff("GET", "/admin/api/meta", None).await.1;
    assert_eq!(meta["resources"][0]["fields"][0]["readonly"], true);
}

#[tokio::test]
async fn refuses_fields_that_cant_be_edited_in_a_cell() {
    let ctx = context().await;
    let mounts = |field: Field| {
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(with(field))
            .mount(Router::new(), &ctx)
            .is_ok()
    };
    assert!(mounts(Field::text("name").inline_editable()));
    for field in [
        Field::text("name").readonly(),
        Field::datetime("created_at"),
        Field::computed("label", |_| "x".into()),
        Field::text("name").hide_on_index(),
        Field::text("name").hide_on_form(),
        Field::textarea("description"),
        Field::password("name", |p| Ok(p.to_string())),
        Field::file("description"),
        Field::json("description"),
        Field::rich_text("description"),
        tags_field(("product_id", "category_id")),
    ] {
        let key = field.key().to_string();
        assert!(!mounts(field.inline_editable()), "{key}");
    }
}
