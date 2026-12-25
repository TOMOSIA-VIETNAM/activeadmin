use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{self, accounts, admin_changes, App};

const BASE: &str = "/admin/api/resources/arrays";

pub fn resource() -> Resource {
    Resource::new::<accounts::Entity, accounts::ActiveModel>("arrays", "Arrays")
        .field(Field::email("email"))
        .field(Field::password("password", |value| {
            Ok(format!("hash-{value}"))
        }))
        .field(Field::text("role").default("member"))
        .field(
            Field::array_column("settings")
                .label("Stored entries")
                .array_page_size(2),
        )
        .field(
            Field::array("line_items", |record| record["settings"].clone())
                .label("Calculated entries")
                .array_columns(&[("name", "Name"), ("quantity", "Quantity")])
                .array_page_size(2),
        )
        .exportable()
}

#[tokio::test]
async fn stored_and_computed_arrays_keep_their_distinct_write_policies() {
    let ctx = support::context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(accounts::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(resource())
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    let field = &meta["resources"][0]["fields"][4];
    assert_eq!(field["kind"], "array");
    assert_eq!(field["readonly"], true);
    assert_eq!(field["array"]["rows_per_page"], 2);
    assert_eq!(
        field["array"]["columns"][0],
        json!({"key":"name","label":"Name"})
    );

    let entries =
        json!([{"name":"Cable","quantity":2,"note":"private"},{"name":"Adapter","quantity":1}]);
    let (code, row) = app
        .post(
            BASE,
            json!({
                "email":"one@example.test","password":"test","settings":entries
            }),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    assert_eq!(row["settings"], entries);
    assert_eq!(
        row["line_items"],
        json!([{"name":"Cable","quantity":2},{"name":"Adapter","quantity":1}])
    );
    let url = format!("{BASE}/{}", row["id"]);
    let (_, list) = app.get(BASE).await;
    assert_eq!(list["rows"][0]["line_items"], row["line_items"]);

    for (key, invalid) in [
        ("settings", json!({"name":"bad"})),
        ("settings", json!(["bad"])),
        ("line_items", json!([])),
    ] {
        let (code, error) = app
            .send(
                "PATCH",
                &url,
                Some("admin"),
                Some(json!({(key):invalid})),
                Some("vi"),
            )
            .await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert!(error["errors"][key].is_string());
    }
    let changed = json!([{"name":"Display","quantity":3}]);
    let (code, row) = app
        .patch(&url, json!({"settings":changed.to_string()}))
        .await;
    assert_eq!(code, StatusCode::OK, "{row}");
    assert_eq!(row["settings"], changed);
    let (_, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(history[0]["changes"]["settings"], json!([entries, changed]));
    assert!(history[0]["changes"].get("line_items").is_none());
    let (_, csv) = support::page(&app, &format!("{BASE}/export")).await;
    assert!(csv.contains("Name=Display, Quantity=3"), "{csv}");
}

#[tokio::test]
async fn mount_refuses_invalid_array_declarations() {
    let ctx = support::context().await;
    for field in [
        Field::array_column("email"),
        Field::array("settings", |_| Value::Null),
        Field::array_column("settings").array_page_size(0),
        Field::array_column("settings").array_columns(&[("key", "Key"), ("key", "Repeat")]),
        Field::array_column("settings").default(json!([1])),
        Field::email("email").array_page_size(5),
    ] {
        let resource = Resource::new::<accounts::Entity, accounts::ActiveModel>("arrays", "Arrays")
            .field(field);
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(mounted.is_err(), "{mounted:?}");
    }
}
