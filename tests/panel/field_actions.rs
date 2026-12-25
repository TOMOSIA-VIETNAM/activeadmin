use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{app_with, categories_resource, context, products, PRODUCTS};

fn products_with(sku: Field) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status").default("ready"))
        .field(sku)
        .authorize(|_, pid, action| async move { pid != "no_update" || action != Action::Update })
}

fn generate() -> Field {
    Field::text("description").suffix_action("generate", "Generate", |action| async move {
        let name = action.values["name"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        match name.as_str() {
            "boom" => Err("No name to build from".to_string()),
            "object" => Ok(json!({"no": "good"})),
            _ => Ok(json!(format!(
                "SKU-{}-{}",
                name.to_uppercase(),
                action.record.map_or("new".to_string(), |id| id.to_string())
            ))),
        }
    })
}

#[tokio::test]
async fn a_field_button_fills_in_a_value_from_the_form() {
    let app = app_with(products_with(generate())).await;
    let (_, product) = app
        .post(PRODUCTS, json!({"name": "Mouse", "price": 5}))
        .await;
    let (code, meta) = app.get("/admin/api/meta").await;
    assert_eq!(code, StatusCode::OK);
    let fields = &meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap()["fields"];
    let sku = fields
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "description")
        .unwrap();
    assert_eq!(
        sku["field_action"],
        json!({"key": "generate", "label": "Generate"})
    );
    let action = "/admin/api/resources/products/fields/description/action";

    let (code, new) = app
        .post(action, json!({"values": {"name": "kb", "price": 1}}))
        .await;
    assert_eq!(code, StatusCode::OK, "{new}");
    assert_eq!(new["value"], "SKU-KB-new");
    let (_, edit) = app
        .post(
            action,
            json!({"record": product["id"].to_string(), "values": {"name": "kb"}}),
        )
        .await;
    assert_eq!(edit["value"], format!("SKU-KB-{}", product["id"]), "{edit}");

    // The app's refusal lands under the field; nothing was saved.
    let (code, refused) = app.post(action, json!({"values": {"name": "boom"}})).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    assert_eq!(refused["errors"]["description"], "No name to build from");
    let (code, odd) = app
        .post(action, json!({"values": {"name": "object"}}))
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{odd}");
    assert!(odd["errors"]["description"].is_string(), "{odd}");
    let (_, saved) = app.get(&format!("{PRODUCTS}/{}", product["id"])).await;
    assert_eq!(saved["description"], serde_json::Value::Null);

    // Who may not change the record may not ask for its value either.
    let body = json!({"record": product["id"].to_string(), "values": {"name": "kb"}});
    let (code, _) = app
        .send("POST", action, Some("no_update"), Some(body), None)
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    // A field without a button, or none at all, is not found.
    for field in ["name", "nothing"] {
        let url = format!("/admin/api/resources/products/fields/{field}/action");
        assert_eq!(
            app.post(&url, json!({"values": {}})).await.0,
            StatusCode::NOT_FOUND
        );
    }
}

#[tokio::test]
async fn mount_refuses_a_button_that_does_not_suit_its_field() {
    let ctx = context().await;
    let button = |field: Field| field.suffix_action("go", "Go", |_| async { Ok(json!("x")) });
    for (wrong, why) in [
        (button(Field::select("status", &[("a", "A")])), "a select"),
        (button(Field::text("description").readonly()), "readonly"),
        (
            Field::text("description").suffix_action("", "Go", |_| async { Ok(json!("x")) }),
            "no key",
        ),
        (
            Field::text("description").suffix_action("go", " ", |_| async { Ok(json!("x")) }),
            "no label",
        ),
    ] {
        let active_admin = ActiveAdmin::new("T")
            .open_by_default()
            .resource(products_with(wrong))
            .resource(categories_resource())
            .authorize(|_, _| async { true });
        let error = active_admin
            .mount(Router::new(), &ctx)
            .err()
            .unwrap_or_else(|| panic!("mount accepted {why}"))
            .to_string();
        assert!(error.contains("suffix_action"), "{why}: {error}");
    }
}
