use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Align, CustomAction, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{self, products};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
}

#[tokio::test]
async fn index_columns_advertise_only_the_declared_overrides() {
    let app = support::app_with(
        products()
            .field(
                Field::text("name")
                    .align(Align::Right)
                    .index_class("report-label")
                    .index_data("report-key", "name"),
            )
            .field(
                Field::number("price")
                    .align(Align::Center)
                    .inline_editable(),
            )
            .field(Field::text("description").align(Align::Left))
            .field(Field::text("status")),
    )
    .await;
    let (code, meta) = app.get("/admin/api/meta").await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    let resource = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|resource| resource["name"] == "products")
        .unwrap();
    let fields = resource["fields"].as_array().unwrap();
    assert_eq!(fields[0]["align"], "right");
    assert_eq!(fields[0]["index_class"], "report-label");
    assert_eq!(fields[0]["index_data"], json!({"report-key":"name"}));
    assert_eq!(fields[1]["align"], "center");
    assert_eq!(fields[2]["align"], "left");
    for attribute in ["align", "index_class", "index_data"] {
        assert!(fields[3].get(attribute).is_none());
    }
}

#[tokio::test]
async fn mount_rejects_invalid_or_unused_column_customization() {
    let ctx = support::context().await;
    for (field, option) in [
        (
            Field::text("name").hide_on_index().align(Align::Center),
            "index column",
        ),
        (Field::text("name").index_class("  "), "`index_class`"),
        (
            Field::text("name").index_data("Report", "value"),
            "`index_data`",
        ),
        (
            Field::text("name").index_data("report--key", "value"),
            "`index_data`",
        ),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products().field(field))
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(option)),
            "{result:?}"
        );
    }

    let action = CustomAction::new("run", "Run", |_, _| async { Ok("Done".into()) })
        .field(Field::text("example").align(Align::Center));
    let result = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products().action(action))
        .mount(Router::new(), &ctx);
    assert!(
        matches!(&result, Err(error) if error.to_string().contains("action field `example` has no index column")),
        "{result:?}"
    );
}
