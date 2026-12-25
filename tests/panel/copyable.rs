use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomAction, Field, Resource, View};
use axum::{http::StatusCode, Router};

use crate::support::{self, products, PRODUCTS};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
}

#[tokio::test]
async fn advertises_copying_for_visible_fields_and_preserves_view_formatting() {
    let resource = products()
        .field(
            Field::text("name")
                .copyable()
                .format_on(View::Index, |value, _| {
                    format!("List {}", value.as_str().unwrap())
                })
                .format_on(View::Show, |value, _| {
                    format!("Show {}", value.as_str().unwrap())
                })
                .visible_if(|_, pid| async move { pid == "admin" }),
        )
        .field(Field::number("price"))
        .field(Field::text("status"));
    let app = support::app_with(resource).await;
    app.product("Reference", 4).await;
    let (code, meta) = app.get("/admin/api/meta").await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    let resource = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|resource| resource["name"] == "products")
        .unwrap();
    assert_eq!(resource["fields"][0]["copyable"], true);
    assert!(resource["fields"][1].get("copyable").is_none());
    let (_, index) = app.get(PRODUCTS).await;
    assert_eq!(index["rows"][0]["_formatted"]["name"], "List Reference");
    let (_, record) = app.get(&format!("{PRODUCTS}/1")).await;
    assert_eq!(record["_formatted"]["name"], "Show Reference");

    let (code, index) = app.staff("GET", PRODUCTS, None).await;
    assert_eq!(code, StatusCode::OK, "{index}");
    assert!(index["rows"][0].get("name").is_none());
    assert!(index["rows"][0]["_formatted"].get("name").is_none());
    let (_, record) = app.staff("GET", &format!("{PRODUCTS}/1"), None).await;
    assert!(record.get("name").is_none());
    assert!(record["_formatted"].get("name").is_none());
}

#[tokio::test]
async fn boot_rejects_copying_fields_without_a_text_value_in_a_display_view() {
    let ctx = support::context().await;
    for field in [
        Field::text("name")
            .hide_on_index()
            .hide_on_show()
            .copyable(),
        Field::text("name").component("custom").copyable(),
        Field::password("name", |value| Ok(value.to_string())).copyable(),
        Field::markdown("description").copyable(),
        Field::text("input").virtual_input().copyable(),
    ] {
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products().field(field))
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&mounted, Err(error) if error.to_string().contains("`copyable`")),
            "{mounted:?}"
        );
    }

    let action = CustomAction::new("run", "Run", |_, _| async { Ok("Done".into()) })
        .field(Field::text("input").copyable());
    let mounted = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products().action(action))
        .mount(Router::new(), &ctx);
    assert!(
        matches!(&mounted, Err(error) if error.to_string().contains("action field `input` cannot be `copyable`")),
        "{mounted:?}"
    );
}
