//! Sliders: a number, and a range with two handles.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{categories_resource, context, App};

mod offers {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "offers")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub discount: i64,
        pub price: Option<Json>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const OFFERS: &str = "/admin/api/resources/offers";

fn offers() -> Resource {
    Resource::new::<offers::Entity, offers::ActiveModel>("offers", "Offers")
        .field(Field::text("name"))
        .field(Field::slider("discount", 0, 100).step(5))
        .field(Field::slider_range("price", 0, 1000).step(10))
        .exportable()
}

async fn app_with(resource: Resource) -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(offers::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

async fn made(app: &App, discount: Value, price: Value) -> (StatusCode, Value) {
    app.post(
        OFFERS,
        json!({ "name": "x", "discount": discount, "price": price }),
    )
    .await
}

#[tokio::test]
async fn a_number_stays_between_the_ends_and_on_the_steps() {
    let app = app_with(offers()).await;
    let (code, row) = made(&app, json!(55), json!(null)).await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    for bad in [json!(-5), json!(105), json!(52), json!("a lot")] {
        let (code, error) = made(&app, bad.clone(), json!(null)).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {error}");
        assert!(error["errors"]["discount"].is_string(), "{error}");
    }
    // The ends themselves are fine.
    for edge in [json!(0), json!(100)] {
        assert_eq!(made(&app, edge, json!(null)).await.0, StatusCode::CREATED);
    }
}

#[tokio::test]
async fn a_range_is_two_numbers_in_order_within_the_ends() {
    let app = app_with(offers()).await;
    let (code, row) = made(&app, json!(0), json!([100, 500])).await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    assert_eq!(row["price"], json!([100, 500]));
    // The form may send numbers as text.
    let (_, row) = made(&app, json!(0), json!(["20", "80"])).await;
    assert_eq!(row["price"], json!([20, 80]));
    // A range of one value is a range.
    assert_eq!(
        made(&app, json!(0), json!([300, 300])).await.0,
        StatusCode::CREATED
    );

    for bad in [
        json!([500, 100]),
        json!([100]),
        json!([1, 2, 3]),
        json!([-10, 100]),
        json!([0, 1010]),
        json!([105, 500]),
        json!(["a", "b"]),
        json!({ "low": 1, "high": 2 }),
        json!(5),
    ] {
        let (code, error) = made(&app, json!(0), bad.clone()).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {error}");
        assert!(error["errors"]["price"].is_string(), "{bad}: {error}");
    }
}

#[tokio::test]
async fn a_range_may_be_left_out_unless_required() {
    let app = app_with(offers()).await;
    let (_, row) = made(&app, json!(0), json!(null)).await;
    assert!(row["price"].is_null(), "{row}");
    let (_, row) = made(&app, json!(0), json!("")).await;
    assert!(row["price"].is_null(), "{row}");

    let required = Resource::new::<offers::Entity, offers::ActiveModel>("offers", "Offers")
        .field(Field::text("name"))
        .field(Field::slider("discount", 0, 100))
        .field(Field::slider_range("price", 0, 1000).required());
    let app = app_with(required).await;
    let (code, _) = made(&app, json!(0), json!(null)).await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn is_told_to_the_interface_and_exported_as_words() {
    let app = app_with(offers()).await;
    made(&app, json!(5), json!([100, 500])).await;
    let (_, meta) = app.get("/admin/api/meta").await;
    let resource = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "offers")
        .unwrap();
    let field = |key: &str| {
        resource["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["key"] == key)
            .unwrap()
            .clone()
    };
    assert_eq!(
        field("discount")["slider"],
        json!({ "min": 0.0, "max": 100.0, "step": 5.0 })
    );
    assert_eq!(
        field("price")["slider"],
        json!({ "min": 0.0, "max": 1000.0, "step": 10.0 })
    );
    assert_eq!(field("price")["kind"], "range");
    assert!(field("name").get("slider").is_none());

    let (status, _, body) = app
        .raw("GET", &format!("{OFFERS}/export"), "admin", Vec::new())
        .await;
    assert_eq!(status, StatusCode::OK);
    let text = String::from_utf8(body).unwrap();
    assert!(text.contains("100 – 500"), "{text}");
}

#[tokio::test]
async fn refuses_what_would_not_work() {
    let app_for = |field: Field| async move {
        let ctx = context().await;
        let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(offers::Entity);
        ctx.db.execute(&table).await.unwrap();
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                Resource::new::<offers::Entity, offers::ActiveModel>("offers", "Offers")
                    .field(field),
            )
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    for (field, said) in [
        (Field::slider("discount", 10, 10), "`min` below its `max`"),
        (Field::slider("discount", 10, 0), "`min` below its `max`"),
        (Field::slider("discount", 0, 100).step(0), "`step`"),
        (Field::slider("discount", 0, 100).step(500), "`step`"),
        (
            Field::slider("discount", 0, 100).max(0),
            "`min` below its `max`",
        ),
        (Field::slider_range("discount", 0, 100), "JSON column"),
        (
            Field::slider_range("price", 0, 100).sortable(),
            "can't be `sortable`",
        ),
        (
            Field::slider_range("price", 0, 100).filterable(),
            "can't be `sortable` or `filterable`",
        ),
        (Field::slider_range("price", 0, 100).unique(), "unique"),
    ] {
        let refused = app_for(field).await;
        assert!(refused.contains(said), "{said}: {refused}");
    }
}
