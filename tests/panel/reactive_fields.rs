use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{self, products, PRODUCTS};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
}

fn slug(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase()
}

#[tokio::test]
async fn previews_and_saves_the_validated_generated_value() {
    let resource = products()
        .field(Field::text("name").parse(|value| value.as_str().map(|text| text.trim().into())))
        .field(
            Field::text("description")
                .derive_from("name", slug)
                .min_len(3),
        )
        .field(Field::number("price"))
        .field(Field::text("status"))
        .authorize(|_, pid, action| async move { pid != "readonly" || action == Action::Read })
        .authorize_record(
            |_, pid, _, row| async move { pid != "staff" || row["status"] != "sealed" },
        );
    let app = support::app_with(resource).await;
    let preview = format!("{PRODUCTS}/derive/description");
    let (code, response) = app.post(&preview, json!({"value":"  Hello World  "})).await;
    assert_eq!(code, StatusCode::OK, "{response}");
    assert_eq!(response["value"], "hello-world");
    let (code, refused) = app.post(&preview, json!({"value":"A"})).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    assert!(refused["errors"]["description"].is_string(), "{refused}");
    assert_eq!(
        app.as_user(
            "readonly",
            "POST",
            &preview,
            Some(json!({"value":"Changed"}))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );

    let (code, row) = app
        .post(
            PRODUCTS,
            json!({
                "name":"Hello World","price":4,"status":"sealed","description":"Forged"
            }),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    assert_eq!(row["description"], "hello-world");
    let record = row["id"].to_string();
    let url = format!("{PRODUCTS}/{record}");
    let (code, refused) = app
        .staff(
            "POST",
            &preview,
            Some(json!({"record":record,"value":"New Name"})),
        )
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN, "{refused}");

    let (code, row) = app
        .patch(&url, json!({"price":5,"description":"Forged"}))
        .await;
    assert_eq!(code, StatusCode::OK, "{row}");
    assert_eq!(row["description"], "hello-world");
    let (code, refused) = app.patch(&url, json!({"name":"B"})).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    assert!(refused["errors"]["description"].is_string(), "{refused}");

    let (code, row) = app.patch(&url, json!({"name":"New Name"})).await;
    assert_eq!(code, StatusCode::OK, "{row}");
    assert_eq!(row["description"], "new-name");
    let (code, row) = app.get(&url).await;
    assert_eq!(code, StatusCode::OK, "{row}");
    assert_eq!(row["description"], "new-name");
}

#[tokio::test]
async fn reactive_choices_reload_and_reject_values_for_the_old_parent() {
    let resource = products()
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::select(
            "status",
            &[("north", "North"), ("south", "South")],
        ))
        .field(
            Field::select_from("description", |form| async move {
                match form.record.as_ref().and_then(|row| row["status"].as_str()) {
                    Some("north") => vec![("river".into(), "River".into())],
                    Some("south") => vec![("harbor".into(), "Harbor".into())],
                    _ => vec![],
                }
            })
            .react_on("status"),
        );
    let app = support::app_with(resource).await;
    let options = format!("{PRODUCTS}/options/description");
    for (parent, id, label) in [("north", "river", "River"), ("south", "harbor", "Harbor")] {
        let (code, choices) = app.get(&format!("{options}?with.status={parent}")).await;
        assert_eq!(code, StatusCode::OK, "{choices}");
        assert_eq!(choices, json!([{"id":id,"label":label}]));
    }

    let (code, row) = app
        .post(
            PRODUCTS,
            json!({"name":"A","price":5,"status":"north","description":"river"}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    let url = format!("{PRODUCTS}/{}", row["id"]);
    let (code, response) = app
        .patch(&url, json!({"status":"south","description":"river"}))
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{response}");
    assert!(response["errors"]["description"].is_string(), "{response}");
    let (code, saved) = app
        .patch(&url, json!({"status":"south","description":"harbor"}))
        .await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert_eq!(saved["description"], "harbor");
}

#[tokio::test]
async fn fails_to_mount_for_unsupported_reactive_declarations() {
    let ctx = support::context().await;
    for (field, error) in [
        (
            Field::text("description").derive_from("missing", slug),
            "`derive_from`",
        ),
        (
            Field::text("description").derive_from("description", slug),
            "`derive_from`",
        ),
        (
            Field::text("description")
                .derive_from("name", slug)
                .inline_editable(),
            "`derive_from`",
        ),
        (Field::text("description").react_on("name"), "`depends_on`"),
    ] {
        let resource = products().field(Field::text("name")).field(field);
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&mounted, Err(found) if found.to_string().contains(error)),
            "{mounted:?}"
        );
    }
}
