use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{admin_changes, context, products, App};

const PRODUCTS: &str = crate::support::PRODUCTS;
const PREVIEW: &str = "/admin/api/resources/products/import/preview";
const IMPORT: &str = "/admin/api/resources/products/import";

fn resource() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status").default("draft"))
        .field(Field::textarea("description").visible_if(|_, pid| async move { pid == "admin" }))
        .authorize(|_, pid, action| async move { pid != "reader" || action == Action::Read })
        .rows(|_, pid| async move {
            if pid == "admin" {
                Rows::All
            } else {
                Condition::all()
                    .add(products::Column::Name.ne("Outside"))
                    .into()
            }
        })
        .before_save(|mut context| async move {
            context.set("description", format!("Made by {}", context.user_pid));
            Ok(context)
        })
}

async fn fixture() -> App {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .resource(resource().importable(&["name", "price", "description"]))
            .mount(Router::new(), &ctx)
            .unwrap(),
    }
}

fn confirmed(csv: &str, preview: &Value) -> Value {
    json!({ "csv": csv, "mapping": preview["mapping"], "token": preview["token"] })
}

#[tokio::test]
async fn maps_csv_then_uses_normal_writes_and_refuses_to_replay_a_preview() {
    let app = fixture().await;
    let csv = "\u{feff}Product title,price,Ignore\r\n\"Mouse, blue\",40,\"first\r\nsecond\"\r\nOutside,41,skip\r\n";
    let (_, auto) = app
        .staff("POST", PREVIEW, Some(json!({ "csv": csv })))
        .await;
    assert_eq!(auto["mapping"], json!([null, "price", null]));
    assert_eq!(auto["errors"][0]["line"], 2);
    assert!(auto["errors"][0]["fields"]["name"].is_string());
    assert_eq!(auto["errors"][1]["line"], 4);
    assert!(auto["token"].is_null());
    let (status, preview) = app
        .staff(
            "POST",
            PREVIEW,
            Some(json!({
                "csv": csv, "mapping": ["name", "price", null],
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["rows"], 2);
    assert_eq!(
        preview["sample"][0]["cells"],
        json!(["Mouse, blue", "40", "first\r\nsecond"])
    );
    assert_eq!(preview["errors"], json!([]));
    assert_eq!(
        app.get(PRODUCTS).await.1["total"],
        0,
        "preview must not write"
    );
    let confirm = confirmed(csv, &preview);
    let (status, body) = app.post(IMPORT, confirm.clone()).await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "different preview owner: {body}"
    );
    let (status, result) = app.staff("POST", IMPORT, Some(confirm.clone())).await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["created"], 1);
    assert_eq!(result["errors"][0]["line"], 4);
    let (_, page) = app.get(PRODUCTS).await;
    assert_eq!(page["total"], 1, "{page}");
    let row = &page["rows"][0];
    assert_eq!(row["name"], "Mouse, blue");
    let (_, saved) = app.get(&format!("{PRODUCTS}/{}", row["id"])).await;
    assert_eq!(saved["description"], "Made by staff");
    let (_, events) = app.get(&format!("{PRODUCTS}/{}/history", row["id"])).await;
    assert_eq!(events[0]["action"], "create");
    assert_eq!(events[0]["user"], "staff");
    assert_eq!(
        app.staff("POST", IMPORT, Some(confirm)).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(app.get(PRODUCTS).await.1["total"], 1);
}

#[tokio::test]
async fn rejects_changed_sources_unavailable_fields_and_malformed_rows() {
    let app = fixture().await;
    let csv = "name,price\nMouse,42\n";
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["importable"], true);
    let (_, meta) = app
        .send("GET", "/admin/api/meta", Some("reader"), None, None)
        .await;
    assert!(meta["resources"][0].get("importable").is_none());
    let (status, _) = app
        .send(
            "POST",
            PREVIEW,
            Some("reader"),
            Some(json!({"csv":csv})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    for mapping in [json!(["name", "description"]), json!(["name", "name"])] {
        let (status, body) = app
            .staff("POST", PREVIEW, Some(json!({"csv":csv,"mapping":mapping})))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(body["errors"]["mapping"].is_string());
    }
    for invalid in ["name,price\nMouse", "name,price\n", "name,\nMouse,42"] {
        let (status, body) = app.post(PREVIEW, json!({"csv":invalid})).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(body["errors"]["csv"].is_string());
    }
    let (status, invalid) = app
        .send(
            "POST",
            PREVIEW,
            Some("admin"),
            Some(json!({"csv":"name,price\nMouse,invalid"})),
            Some("vi"),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{invalid}");
    assert!(invalid["errors"][0]["fields"]["price"]
        .as_str()
        .unwrap()
        .contains("không hợp lệ"));
    let (_, preview) = app.post(PREVIEW, json!({"csv":csv})).await;
    assert!(preview["token"].is_string(), "{preview}");
    let (status, _) = app
        .post(IMPORT, confirmed("name,price\nChanged,42\n", &preview))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(app.get(PRODUCTS).await.1["total"], 0);
}

#[tokio::test]
async fn mount_refuses_invalid_import_declarations() {
    let ctx = context().await;
    for fields in [vec![], vec!["missing"], vec!["name", "name"], vec!["id"]] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .locale("vi")
            .resource(resource().importable(&fields))
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(
            error.to_string().contains("nhập CSV") || error.to_string().contains("Nhập CSV"),
            "{error}"
        );
    }
}
