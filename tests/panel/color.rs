//! A color picked or typed as hex.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{context, App};

const BRANDS: &str = "/admin/api/resources/brands";

mod brands {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "brands")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub brand_color: Option<String>,
        pub accent: String,
        pub rank: Option<i64>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn active_admin(fields: Vec<Field>) -> ActiveAdmin {
    let resource = Resource::new::<brands::Entity, brands::ActiveModel>("brands", "Brands");
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(fields.into_iter().fold(resource, Resource::field))
        .authorize(|_, _| async { true })
}

async fn app() -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(brands::Entity);
    ctx.db.execute(&table).await.unwrap();
    let fields = vec![
        Field::text("name"),
        Field::color_picker("brand_color"),
        Field::color_picker("accent"),
    ];
    App {
        router: active_admin(fields).mount(Router::new(), &ctx).unwrap(),
    }
}

#[tokio::test]
async fn the_interface_is_told_it_is_a_color() {
    let app = app().await;
    let meta = app.get("/admin/api/meta").await.1;
    let fields = &meta["resources"][0]["fields"];
    assert_eq!(fields[1]["kind"], "color");
    assert_eq!(fields[1]["required"], false);
    assert_eq!(fields[2]["required"], true);
}

#[tokio::test]
async fn a_color_is_kept_as_six_lower_case_digits() {
    let app = app().await;
    for (typed, kept) in [
        ("#3B82F6", "#3b82f6"),
        ("3b82f6", "#3b82f6"),
        ("#38F", "#3388ff"),
    ] {
        let (status, row) = app
            .post(
                BRANDS,
                json!({ "name": "A", "brand_color": typed, "accent": "#000" }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{typed}: {row}");
        assert_eq!(row["brand_color"], kept, "{typed}");
        assert_eq!(row["accent"], "#000000");
    }
}

#[tokio::test]
async fn something_that_is_not_a_color_is_refused() {
    let app = app().await;
    for typed in ["red", "#12", "#12345", "#ggg", "rgb(1,2,3)"] {
        let (status, body) = app
            .post(
                BRANDS,
                json!({ "name": "A", "brand_color": typed, "accent": "#fff" }),
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{typed}: {body}");
        assert!(body["errors"]["brand_color"].is_string(), "{body}");
    }
}

#[tokio::test]
async fn blank_is_nothing_where_the_column_allows_and_refused_where_it_does_not() {
    let app = app().await;
    let (status, row) = app
        .post(
            BRANDS,
            json!({ "name": "A", "brand_color": "", "accent": "#fff" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["brand_color"], json!(null));
    let (status, body) = app
        .post(
            BRANDS,
            json!({ "name": "A", "brand_color": "", "accent": "" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["accent"].is_string(), "{body}");
}

#[tokio::test]
async fn refuses_a_color_that_cannot_work() {
    let ctx = context().await;
    for (fields, why) in [
        (vec![Field::color_picker("rank")], "text"),
        (
            vec![Field::color_picker("brand_color").filterable()],
            "filterable",
        ),
        (vec![Field::color_picker("brand_color").unique()], "unique"),
    ] {
        let error = active_admin(fields).mount(Router::new(), &ctx).unwrap_err();
        assert!(error.to_string().contains(why), "{why}: {error}");
    }
}
