use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CheckboxOption, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{self, accounts, admin_changes, App};

fn list() -> Field {
    Field::checkbox_list(
        "settings",
        &[
            CheckboxOption::new("read", "Read").description("Can read"),
            CheckboxOption::new("write", "Write").image("https://images.example.test/write.png"),
        ],
    )
    .inline_search()
}

fn group() -> Field {
    Field::boolean_group("settings", &[("read", "Read"), ("write", "Write")])
}

fn accounts(name: &str, field: Field) -> Resource {
    Resource::new::<accounts::Entity, accounts::ActiveModel>(name, "Accounts")
        .field(Field::email("email"))
        .field(Field::password("password", |value| {
            Ok(format!("hash-{value}"))
        }))
        .field(Field::text("role").default("member"))
        .field(field)
        .exportable()
}

async fn app() -> App {
    let ctx = support::context().await;
    for table in [
        Schema::new(DbBackend::Sqlite).create_table_from_entity(accounts::Entity),
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(accounts("groups", group()))
            .resource(accounts("lists", list()))
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    }
}

#[tokio::test]
async fn saves_named_booleans_and_exports_checked_labels() {
    let app = app().await;
    let base = "/admin/api/resources/groups";
    let (code, row) = app
        .post(
            base,
            json!({"email":"a@example.test","password":"secret","settings":["read"]}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    assert_eq!(row["settings"], json!({"read":true,"write":false}));
    let url = format!("{base}/{}", row["id"]);
    for settings in [json!({"read":"true"}), json!({"unknown":true}), json!(true)] {
        let (code, error) = app.patch(&url, json!({"settings":settings})).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert!(error["errors"]["settings"].is_string());
    }
    let (code, saved) = app.patch(&url, json!({"settings":{"write":true}})).await;
    assert_eq!(code, StatusCode::OK, "{saved}");
    assert_eq!(saved["settings"], json!({"read":false,"write":true}));
    let (_, csv) = support::page(&app, &format!("{base}/export")).await;
    assert!(csv.contains("Write") && !csv.contains("false"), "{csv}");
    let (_, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(
        history[0]["changes"]["settings"],
        json!([{"read":true,"write":false},{"read":false,"write":true}])
    );
}

#[tokio::test]
async fn stores_checkbox_list_ids_and_validates_declarations() {
    let app = app().await;
    let base = "/admin/api/resources/lists";
    let (code, row) = app.post(base, json!({"email":"b@example.test","password":"secret","settings":["write","read","write"]})).await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    assert_eq!(row["settings"], json!(["read", "write"]));
    let url = format!("{base}/{}", row["id"]);
    let (code, refused) = app.patch(&url, json!({"settings":["unknown"]})).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    let (_, csv) = support::page(&app, &format!("{base}/export")).await;
    assert!(csv.contains("Read; Write"), "{csv}");

    let ctx = support::context().await;
    for (field, expected) in [
        (Field::boolean_group("settings", &[]), "unique nonblank"),
        (
            Field::checkbox_list(
                "settings",
                &[CheckboxOption::new("item", "Item").image("file:///example")],
            ),
            "HTTP or HTTPS",
        ),
        (Field::text("role").inline_search(), "checkbox_list"),
    ] {
        let resource =
            Resource::new::<accounts::Entity, accounts::ActiveModel>("accounts", "Accounts")
                .field(field);
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(expected)),
            "{result:?}"
        );
    }
}
