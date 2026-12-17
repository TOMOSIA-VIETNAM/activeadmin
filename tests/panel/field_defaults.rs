use axum::Router;
use stationmaster::{Field, Kind, Station};

use crate::support::{categories_resource, context, products};
use stationmaster::Resource;

fn products_resource() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::number("category_id").no_defaults())
}

async fn mounted(station: Station) -> crate::support::App {
    let ctx = context().await;
    let router = station
        .resource(products_resource())
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    crate::support::App { router }
}

#[tokio::test]
async fn a_kind_gets_its_default_unless_the_field_opts_out() {
    let app = mounted(Station::new("T").field_defaults(|kind, f| match kind {
        Kind::Number => f.sortable(),
        _ => f,
    }))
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
    let station = Station::new("T")
        .field_defaults(|_, f| f.sortable().searchable())
        .resource(
            categories_resource().field(Field::password("secret", |p: &str| Ok(p.to_string()))),
        )
        .authorize(|_, _| async { true });
    assert!(station.mount(Router::new(), &ctx).is_err());
}
