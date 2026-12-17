use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};
use stationmaster::{Action, Field, Resource, Station};
use std::{sync::Arc, time::Duration};
use tokio::sync::Notify;

use crate::support::{
    admin_changes, categories, categories_resource, context, products, products_resource, App,
    CATEGORIES, PRODUCTS,
};

pub fn station() -> Station {
    let child = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::text("status").default("ready"))
        .field(
            Field::belongs_to("category_id", "categories", "name")
                .choices_where(|_| async {
                    Condition::all().add(categories::Column::Name.ne("Forbidden destination"))
                })
                .editable_if(|_, pid| async move { pid != "read_only" }),
        )
        .title("name")
        .authorize(|_, pid, action| async move { pid != "no_update" || action != Action::Update })
        .authorize_record(|_, _, action, row| async move {
            action != Action::Update || row["name"] != "Protected"
        });
    Station::new("Test")
        .locales(&["en", "vi"])
        .resource(categories_resource().has_many_attachable("products", "category_id"))
        .resource(child)
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
}

#[tokio::test]
async fn attachment_moves_rows_and_detachment_clears_the_key() {
    let ctx = context().await;
    let history = Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity);
    ctx.db.execute(&history).await.unwrap();
    let app = App {
        router: station().mount(Router::new(), &ctx).unwrap(),
    };
    let (_, parent) = app.post(CATEGORIES, json!({"name": "This"})).await;
    let (_, former) = app.post(CATEGORIES, json!({"name": "Other"})).await;
    let (_, excluded) = app
        .post(CATEGORIES, json!({"name": "Forbidden destination"}))
        .await;
    let (code, product) = app
        .post(
            PRODUCTS,
            json!({"name":"Mouse", "price":5, "category_id":former["id"]}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{product}");
    let (_, protected) = app
        .post(PRODUCTS, json!({"name":"Protected", "price":5}))
        .await;
    let related = format!(
        "{CATEGORIES}/{}/has_many/products/category_id",
        parent["id"]
    );
    let options = format!("{related}/options");
    let member = format!("{related}/members/{}", product["id"]);
    let protected = format!("{related}/members/{}", protected["id"]);
    let product_url = format!("{PRODUCTS}/{}", product["id"]);
    let excluded_member = format!(
        "{CATEGORIES}/{}/has_many/products/category_id/members/{}",
        excluded["id"], product["id"]
    );

    let (code, choices) = app.get(&format!("{options}?q=Mouse")).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(choices, json!([{"id": product["id"], "label": "Mouse"}]));
    assert_eq!(
        app.get(&format!("{options}?q=Protected")).await.1,
        json!([])
    );

    for pid in ["no_update", "read_only"] {
        for (method, url) in [("GET", &options), ("PUT", &member), ("DELETE", &member)] {
            let (code, error) = app.send(method, url, Some(pid), None, None).await;
            assert_eq!(code, StatusCode::FORBIDDEN, "{error}");
        }
    }
    let (code, error) = app.send("PUT", &protected, Some("admin"), None, None).await;
    assert_eq!(code, StatusCode::FORBIDDEN, "{error}");
    let (code, error) = app.send("DELETE", &member, Some("admin"), None, None).await;
    assert_eq!(code, StatusCode::NOT_FOUND, "{error}");
    let (code, error) = app
        .send("PUT", &excluded_member, Some("admin"), None, None)
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert!(error["errors"]["category_id"].is_string(), "{error}");
    assert_eq!(app.get(&product_url).await.1["category_id"], former["id"]);
    let (code, error) = app.send("PUT", &member, Some("admin"), None, None).await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{error}");
    assert_eq!(app.get(&product_url).await.1["category_id"], parent["id"]);
    assert_eq!(app.get(&related).await.1["rows"][0]["id"], product["id"]);
    assert_eq!(app.get(&options).await.1, json!([]));

    let previous = format!(
        "{CATEGORIES}/{}/has_many/products/category_id/members/{}",
        former["id"], product["id"]
    );
    assert_eq!(
        app.send("DELETE", &previous, Some("admin"), None, None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let (code, error) = app.send("DELETE", &member, Some("admin"), None, None).await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{error}");
    let (code, saved) = app.get(&product_url).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(saved["category_id"], Value::Null);
    assert_eq!(app.get(&related).await.1["rows"], json!([]));
    let history = app.get(&format!("{product_url}/history")).await.1;
    assert_eq!(history[0]["action"], "update", "{history}");
    assert_eq!(history[1]["action"], "update", "{history}");
    assert_eq!(
        history[0]["changes"]["category_id"],
        json!([parent["id"], null])
    );
    assert_eq!(
        history[1]["changes"]["category_id"],
        json!([former["id"], parent["id"]])
    );
}

#[tokio::test]
async fn mount_refuses_attachments_with_a_nonnullable_or_read_only_key() {
    let ctx = context().await;
    for field in [
        Field::belongs_to("price", "categories", "name"),
        Field::belongs_to("category_id", "categories", "name").readonly(),
        Field::belongs_to("category_id", "categories", "name").required(),
    ] {
        let app = Station::new("Test")
            .resource(categories_resource().has_many_attachable("products", &field.key))
            .resource(
                Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                    .field(field),
            )
            .mount(Router::new(), &ctx);
        assert!(app.unwrap_err().to_string().contains("attachable has_many"));
    }
}

#[tokio::test]
async fn detaching_a_record_does_not_clear_a_concurrent_move() {
    let checked = Arc::new(Notify::new());
    let moved = Arc::new(Notify::new());
    let child = products_resource().before_save({
        let (checked, moved) = (checked.clone(), moved.clone());
        move |record| {
            let (checked, moved) = (checked.clone(), moved.clone());
            async move {
                if record.user_pid == "detaching" {
                    checked.notify_one();
                    moved.notified().await;
                }
                Ok(record)
            }
        }
    });
    let ctx = context().await;
    let app = App {
        router: Station::new("Test")
            .resource(categories_resource().has_many_attachable("products", "category_id"))
            .resource(child)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, parent) = app.post(CATEGORIES, json!({"name": "Original"})).await;
    let (_, destination) = app.post(CATEGORIES, json!({"name": "Destination"})).await;
    let (code, product) = app
        .post(
            PRODUCTS,
            json!({"name":"Mouse", "price":5, "status":"draft", "category_id":parent["id"]}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{product}");
    let member = |parent: &Value| {
        format!(
            "{CATEGORIES}/{}/has_many/products/category_id/members/{}",
            parent["id"], product["id"]
        )
    };
    let original = member(&parent);
    let destination_url = member(&destination);
    let detaching = app.send("DELETE", &original, Some("detaching"), None, None);
    let moving = async {
        checked.notified().await;
        let result = app
            .send("PUT", &destination_url, Some("admin"), None, None)
            .await;
        moved.notify_one();
        result
    };
    let ((detach, detail), (attach, error)) =
        tokio::time::timeout(Duration::from_secs(10), async {
            tokio::join!(detaching, moving)
        })
        .await
        .unwrap();
    assert_eq!(attach, StatusCode::NO_CONTENT, "{error}");
    assert_eq!(detach, StatusCode::CONFLICT, "{detail}");
    let (_, saved) = app.get(&format!("{PRODUCTS}/{}", product["id"])).await;
    assert_eq!(saved["category_id"], destination["id"]);
}
