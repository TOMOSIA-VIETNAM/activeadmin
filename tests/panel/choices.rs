//! Narrowing which records a relation may point to.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{
    categories, categories_resource, category, context, item, product_tags, products, tags_field,
    App, PRODUCTS,
};

/// Categories called `Off` are closed; a published product may still take
/// those called `Archive`.
fn category_field() -> Field {
    Field::belongs_to("category_id", "categories", "name").choices_where(|choosing| async move {
        let published = choosing.record.is_some_and(|r| r["status"] == "published");
        let open = Condition::all().add(categories::Column::Name.ne("Off"));
        if published {
            open
        } else {
            open.add(categories::Column::Name.ne("Archive"))
        }
    })
}

async fn app() -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(product_tags::Entity);
    ctx.db.execute(&table).await.unwrap();
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::select(
            "status",
            &[("draft", "Draft"), ("published", "Published")],
        ))
        .field(category_field())
        .field(
            tags_field(("product_id", "category_id")).choices_where(|_| async {
                Condition::all().add(categories::Column::Name.ne("Off"))
            }),
        );
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

async fn offered(app: &App, field: &str, query: &str) -> Vec<String> {
    let (status, body) = app.get(&format!("{PRODUCTS}/options/{field}{query}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mut names: Vec<String> = body
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["label"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

fn product(category: i64, status: &str) -> Value {
    let mut product = item("Mouse", status);
    product["category_id"] = category.into();
    product
}

#[tokio::test]
async fn offers_only_what_may_be_chosen_and_names_the_rest() {
    let app = app().await;
    let off = category(&app, "Off").await;
    category(&app, "Toys").await;
    category(&app, "Archive").await;
    let (_, made) = app.post(PRODUCTS, item("Mouse", "published")).await;

    assert_eq!(offered(&app, "category_id", "").await, ["Toys"]);
    assert_eq!(offered(&app, "tags", "").await, ["Archive", "Toys"]);
    // Judged by the stored record being edited.
    let query = format!("?record={}", made["id"]);
    assert_eq!(
        offered(&app, "category_id", &query).await,
        ["Archive", "Toys"]
    );
    // A filter wants them all, and naming one isn't choosing it.
    assert_eq!(
        offered(&app, "category_id", "?any=1").await,
        ["Archive", "Off", "Toys"]
    );
    assert_eq!(
        offered(&app, "category_id", &format!("?ids={off}")).await,
        ["Off"]
    );
}

#[tokio::test]
async fn refuses_what_may_not_be_chosen_but_lets_it_stay() {
    let app = app().await;
    let off = category(&app, "Off").await;
    let toys = category(&app, "Toys").await;

    let (status, body) = app.post(PRODUCTS, product(off, "draft")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["category_id"].is_string(), "{body}");

    let mut tagged = product(toys, "draft");
    tagged["tags"] = json!([off]);
    let (status, body) = app.post(PRODUCTS, tagged).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["tags"].is_string(), "{body}");

    // Chosen while it could be, then closed.
    let (_, made) = app.post(PRODUCTS, product(toys, "draft")).await;
    app.patch(
        &format!("/admin/api/resources/categories/{toys}"),
        json!({ "name": "Off" }),
    )
    .await;
    let url = format!("{PRODUCTS}/{}", made["id"]);
    let (status, body) = app
        .patch(&url, json!({ "category_id": toys, "price": 2 }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = app.patch(&url, json!({ "category_id": off })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
}
