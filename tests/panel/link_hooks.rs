use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Id, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{
    ConnectionTrait, DatabaseConnection, DatabaseTransaction, DbBackend, Schema, Statement,
};
use serde_json::{json, Value};

use crate::support::{
    categories_resource, category, context, product_tags, products, products_resource, tags_field,
    App, CATEGORIES, PRODUCTS,
};

async fn audit(
    db: &DatabaseTransaction,
    pid: &str,
    owner: Id,
    target: Id,
    linked: bool,
) -> Result<(), String> {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "INSERT INTO link_events (linking, actor, owner_id, target_id) VALUES (?, ?, ?, ?)",
        [
            i32::from(linked).into(),
            pid.into(),
            owner.into(),
            target.into(),
        ],
    ))
    .await
    .map_err(|error| error.to_string())?;
    if (pid == "deny_attach" && linked)
        || (pid == "deny_unlink" && !linked)
        || (pid == "deny_second" && linked && target.as_i64() == Some(2))
    {
        return Err(String::new());
    }
    Ok(())
}

pub async fn tables(db: &DatabaseConnection) {
    db.execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(product_tags::Entity))
        .await
        .unwrap();
    db.execute_unprepared(
        "CREATE TABLE link_events (linking INTEGER, actor TEXT, owner_id INTEGER, target_id INTEGER)",
    ).await.unwrap();
}

fn tags() -> Field {
    tags_field(("product_id", "category_id"))
        .on_link(|db, pid, owner, target| Box::pin(audit(db, pid, owner, target, true)))
        .on_unlink(|db, pid, owner, target| Box::pin(audit(db, pid, owner, target, false)))
}

pub fn active_admin(table: bool) -> ActiveAdmin {
    let field = if table {
        tags().as_association_table()
    } else {
        tags()
    };
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(products_resource().title("name").field(field))
        .resource(
            categories_resource()
                .has_many_attachable("products", "category_id")
                .on_link(|db, pid, owner, target| Box::pin(audit(db, pid, owner, target, true)))
                .on_unlink(|db, pid, owner, target| Box::pin(audit(db, pid, owner, target, false))),
        )
        .authorize(|_, _| async { true })
}

async fn fixture(table: bool) -> (App, DatabaseConnection) {
    let ctx = context().await;
    tables(&ctx.db).await;
    let router = active_admin(table).mount(Router::new(), &ctx).unwrap();
    (App { router }, ctx.db)
}

async fn events(db: &DatabaseConnection) -> Vec<(i32, i64, i64)> {
    db.query_all_raw(Statement::from_string(
        DbBackend::Sqlite,
        "SELECT linking, owner_id, target_id FROM link_events ORDER BY rowid",
    ))
    .await
    .unwrap()
    .into_iter()
    .map(|row| {
        (
            row.try_get("", "linking").unwrap(),
            row.try_get("", "owner_id").unwrap(),
            row.try_get("", "target_id").unwrap(),
        )
    })
    .collect()
}

fn product() -> Value {
    json!({"name":"Mouse", "price":7, "status":"draft"})
}

#[tokio::test]
async fn form_callbacks_and_writes_roll_back_together() {
    let (app, db) = fixture(false).await;
    let ids = [category(&app, "A").await, category(&app, "B").await];
    let mut input = product();
    input["tags"] = json!(ids);
    let (code, error) = app
        .send(
            "POST",
            PRODUCTS,
            Some("deny_attach"),
            Some(input.clone()),
            Some("vi"),
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert_eq!(
        error["errors"]["tags"],
        "Không thể gắn liên kết cho bản ghi."
    );
    assert_eq!(app.get(PRODUCTS).await.1["total"], 0);
    assert!(events(&db).await.is_empty());
    let (code, saved) = app.post(PRODUCTS, input).await;
    assert_eq!(code, StatusCode::CREATED, "{saved}");
    let id = saved["id"].as_i64().unwrap();
    let path = format!("{PRODUCTS}/{id}");
    let attached = vec![(1, id, ids[0]), (1, id, ids[1])];
    assert_eq!(events(&db).await, attached);
    assert_eq!(
        app.patch(&path, json!({"tags":ids})).await.0,
        StatusCode::OK
    );
    assert_eq!(events(&db).await, attached);
    let (code, error) = app
        .send(
            "PATCH",
            &path,
            Some("deny_unlink"),
            Some(json!({"tags":[ids[1]],"price":12})),
            Some("en"),
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert_eq!(error["errors"]["tags"], "The record could not be unlinked.");
    let (_, still) = app.get(&path).await;
    assert_eq!(still["tags"], json!(ids));
    assert_eq!(still["price"], 7);
    assert_eq!(events(&db).await, attached);
    assert_eq!(
        app.patch(&path, json!({"tags":[ids[1]],"price":12}))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        events(&db).await,
        [attached, vec![(0, id, ids[0])]].concat()
    );
}

#[tokio::test]
async fn pivot_writes_and_callbacks_share_the_same_transaction() {
    let (app, db) = fixture(true).await;
    let target = category(&app, "A").await;
    let (_, parent) = app.post(PRODUCTS, product()).await;
    let owner = parent["id"].as_i64().unwrap();
    let panel = format!("{PRODUCTS}/{owner}/many_to_many/tags");
    let path = format!("{panel}/members");
    let attach = json!({"id":target});
    let (code, error) = app
        .send(
            "POST",
            &path,
            Some("deny_attach"),
            Some(attach.clone()),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert_eq!(app.get(&panel).await.1["total"], 0);
    assert!(events(&db).await.is_empty());
    assert_eq!(app.post(&path, attach).await.0, StatusCode::NO_CONTENT);
    let member = format!("{path}/{target}");
    assert_eq!(
        app.send("DELETE", &member, Some("deny_unlink"), None, None)
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(app.get(&panel).await.1["total"], 1);
    assert_eq!(events(&db).await, [(1, owner, target)]);
    assert_eq!(app.delete(&member).await.0, StatusCode::NO_CONTENT);
    assert_eq!(events(&db).await, [(1, owner, target), (0, owner, target)]);
}

#[tokio::test]
async fn a_batch_callback_failure_rolls_back_earlier_attachments() {
    let (app, db) = fixture(false).await;
    let parent = category(&app, "A").await;
    let (_, first) = app.post(PRODUCTS, product()).await;
    let (_, second) = app.post(PRODUCTS, product()).await;
    let ids = [
        first["id"].as_i64().unwrap(),
        second["id"].as_i64().unwrap(),
    ];
    let path = format!("{CATEGORIES}/{parent}/has_many/products/category_id");
    let attach = json!({"ids":ids.map(|id| id.to_string())});
    let (code, error) = app
        .send(
            "POST",
            &format!("{path}/members"),
            Some("deny_second"),
            Some(attach.clone()),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    assert_eq!(app.get(&path).await.1["total"], 0);
    assert!(events(&db).await.is_empty());
    assert_eq!(
        app.post(&format!("{path}/members"), attach).await.0,
        StatusCode::NO_CONTENT
    );
    let member = format!("{path}/members/{}", ids[0]);
    assert_eq!(
        app.send("DELETE", &member, Some("deny_unlink"), None, None)
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(app.get(&path).await.1["total"], 2);
    assert_eq!(
        events(&db).await,
        [(1, parent, ids[0]), (1, parent, ids[1])]
    );
    let next_parent = category(&app, "B").await;
    let destination = format!(
        "{CATEGORIES}/{next_parent}/has_many/products/category_id/members/{}",
        ids[0]
    );
    assert_eq!(
        app.send("PUT", &destination, Some("admin"), None, None)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        events(&db).await,
        [
            (1, parent, ids[0]),
            (1, parent, ids[1]),
            (0, parent, ids[0]),
            (1, next_parent, ids[0])
        ]
    );
}

#[tokio::test]
async fn mount_refuses_callbacks_on_unsupported_declarations() {
    let ctx = context().await;
    for owner in [
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
            .field(Field::text("name").on_link(|_, _, _, _| Box::pin(async { Ok(()) }))),
        products_resource().field(tags().readonly()),
        products_resource()
            .field(tags())
            .save_with(|_| async { Ok(Id::from(1)) }),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(owner)
            .resource(categories_resource())
            .mount(Router::new(), &ctx);
        assert!(result.unwrap_err().to_string().contains("link callbacks"));
    }
    for parent in [
        categories_resource().on_link(|_, _, _, _| Box::pin(async { Ok(()) })),
        categories_resource()
            .has_many("products", "category_id")
            .on_unlink(|_, _, _, _| Box::pin(async { Ok(()) })),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(parent)
            .resource(products_resource())
            .mount(Router::new(), &ctx);
        assert!(result.unwrap_err().to_string().contains("link callbacks"));
    }
}
