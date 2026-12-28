use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, DbBackend, Schema};
use serde_json::json;

use crate::support::{
    categories_resource, category, context, product_tags, products, tags_field, App, CATEGORIES,
    PRODUCTS,
};

pub fn active_admin() -> ActiveAdmin {
    let products = |name, label| {
        Resource::new::<products::Entity, products::ActiveModel>(name, label)
            .field(Field::text("name"))
            .field(Field::number("price"))
            .field(Field::text("status").default("draft"))
            .field(
                Field::belongs_to("category_id", "categories", "name")
                    .visible_if(|_, pid| async move { pid != "no_backlink" }),
            )
            .field(tags_field(("product_id", "category_id")))
            .field(Field::record_link("shortcut", "categories", |_| 1.into()))
            .rows(|_, pid| async move {
                if pid == "scoped" {
                    Condition::all().add(products::Column::Price.lt(10)).into()
                } else {
                    Rows::All
                }
            })
            .authorize(|_, pid, action| async move { pid != "no_read" || action != Action::Read })
    };
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(
            categories_resource()
                .title("name")
                .authorize(|_, pid, action| async move {
                    pid != "no_delete" || action != Action::Delete
                })
                .authorize_record(|_, pid, action, row| async move {
                    pid != "individual" || action != Action::Delete || row["name"] != "Protected"
                }),
        )
        .resource(products("products", "Products"))
        .resource(products("stock", "Stock records"))
        .authorize(|_, _| async { true })
}

pub async fn tables(db: &DatabaseConnection) {
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(product_tags::Entity);
    db.execute(&table).await.unwrap();
}

#[tokio::test]
async fn counts_distinct_dependents_across_references_and_shared_tables() {
    let ctx = context().await;
    tables(&ctx.db).await;
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let first = category(&app, "Shelf").await;
    let second = category(&app, "Box").await;
    let protected = category(&app, "Protected").await;
    let empty = category(&app, "Empty").await;

    for input in [
        json!({"name":"Mouse", "price":5, "category_id":first, "tags":[first,second]}),
        json!({"name":"Screen", "price":15, "tags":[second]}),
        json!({"name":"Cable", "price":3, "category_id":first}),
    ] {
        let (code, row) = app.post(PRODUCTS, input).await;
        assert_eq!(code, StatusCode::CREATED, "{row}");
    }
    let url = format!("{CATEGORIES}/delete-impact");
    let (_, total) = app.post(&url, json!({"ids":[first,second,first]})).await;
    assert_eq!(
        total,
        json!({"items":[{"resource":"Products","count":3}],"restricted":false})
    );
    let (_, one) = app.post(&url, json!({"ids":[first]})).await;
    assert_eq!(
        one,
        json!({"items":[{"resource":"Products","count":2}],"restricted":false})
    );

    for (pid, count) in [("scoped", 2), ("no_backlink", 2), ("no_read", 0)] {
        let (code, data) = app
            .send(
                "POST",
                &url,
                Some(pid),
                Some(json!({"ids":[first,second]})),
                None,
            )
            .await;
        assert_eq!(code, StatusCode::OK, "{data}");
        assert_eq!(data["restricted"], true, "{data}");
        let expected = if count == 0 {
            json!([])
        } else {
            json!([{"resource":"Products","count":count}])
        };
        assert_eq!(data["items"], expected, "{data}");
    }
    for (pid, id) in [("no_delete", first), ("individual", protected)] {
        let (code, _) = app
            .send("POST", &url, Some(pid), Some(json!({"ids":[id]})), None)
            .await;
        assert_eq!(code, StatusCode::FORBIDDEN);
    }
    let (code, none) = app.post(&url, json!({"ids":[empty]})).await;
    assert_eq!(code, StatusCode::OK, "{none}");
    assert_eq!(none, json!({"items":[],"restricted":false}));
    assert_eq!(
        app.delete(&format!("{CATEGORIES}/{first}")).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        app.delete(&format!("{CATEGORIES}/{empty}")).await.0,
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn invalid_dependency_declarations_fail_at_mount() {
    let ctx = context().await;
    for field in [
        Field::belongs_to("category_id", "unknown", "name"),
        tags_field(("not_a_column", "category_id")),
    ] {
        let owner =
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(field);
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(owner)
            .resource(categories_resource())
            .mount(Router::new(), &ctx);
        assert!(result.is_err());
    }
}
