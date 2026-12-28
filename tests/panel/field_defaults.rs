use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Kind};
use axum::Router;

use crate::support::{categories_resource, context, products};
use activeadmin::Resource;

fn products_resource() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::number("category_id").no_defaults())
}

async fn mounted(active_admin: ActiveAdmin) -> crate::support::App {
    let ctx = context().await;
    let router = active_admin
        .resource(products_resource())
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    crate::support::App { router }
}

#[tokio::test]
async fn a_kind_gets_its_default_unless_the_field_opts_out() {
    let app = mounted(ActiveAdmin::new("T").open_by_default().field_defaults(
        |kind, f| match kind {
            Kind::Number => f.sortable(),
            _ => f,
        },
    ))
    .await;
    let (_, meta) = app.get("/admin/api/meta").await;
    let fields = &meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap()["fields"];
    assert_eq!(fields[0]["sortable"], false);
    assert_eq!(fields[1]["sortable"], true);
    assert_eq!(fields[2]["sortable"], false);
}

#[tokio::test]
async fn a_default_that_does_not_suit_a_field_stops_mount() {
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("T")
        .open_by_default()
        .field_defaults(|_, f| f.sortable().searchable())
        .resource(
            categories_resource().field(Field::password("secret", |p: &str| Ok(p.to_string()))),
        )
        .authorize(|_, _| async { true });
    assert!(active_admin.mount(Router::new(), &ctx).is_err());
}
