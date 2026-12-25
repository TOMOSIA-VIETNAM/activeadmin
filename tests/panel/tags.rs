//! Tags kept in a JSON column.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, names, App};

const POSTS: &str = "/admin/api/resources/posts";

mod posts {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "posts")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub keywords: Option<Json>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn posts_resource(keywords: Field) -> Resource {
    Resource::new::<posts::Entity, posts::ActiveModel>("posts", "Posts")
        .field(Field::text("name"))
        .field(keywords)
        .exportable()
}

async fn app(keywords: Field) -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(posts::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(posts_resource(keywords))
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

async fn post(app: &App, name: &str, keywords: Value) -> Value {
    let (status, row) = app
        .post(POSTS, json!({ "name": name, "keywords": keywords }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    row
}

#[tokio::test]
async fn tags_are_trimmed_and_kept_once() {
    let app = app(Field::tags("keywords")).await;
    let row = post(&app, "A", json!([" rust ", "loco", "rust", ""])).await;
    assert_eq!(row["keywords"], json!(["rust", "loco"]));

    let url = format!("{POSTS}/{}", row["id"]);
    let (status, row) = app.patch(&url, json!({ "keywords": [] })).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["keywords"], Value::Null);
}

#[tokio::test]
async fn refuses_what_is_not_a_list_of_tags() {
    let field = Field::tags("keywords")
        .suggestions(&["rust", "loco"])
        .only_suggestions();
    let app = app(field).await;
    for bad in [json!("rust"), json!([1]), json!(["a,b"]), json!(["rails"])] {
        let (status, body) = app
            .post(POSTS, json!({ "name": "X", "keywords": bad }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {body}");
        assert!(body["errors"]["keywords"].is_string(), "{body}");
    }
    post(&app, "A", json!(["loco"])).await;
}

#[tokio::test]
async fn a_filter_finds_a_whole_tag() {
    let app = app(Field::tags("keywords").filterable().searchable()).await;
    post(&app, "A", json!(["rust", "web"])).await;
    post(&app, "B", json!(["rustic"])).await;
    post(&app, "C", json!(["say \"hi\"", "50%", "nhà"])).await;
    for (query, expected) in [
        ("f.keywords=rust", vec!["A"]),
        ("f.keywords=ru", vec![]),
        ("f.keywords=50%25", vec!["C"]),
        ("f.keywords=say%20%22hi%22", vec!["C"]),
        ("f.keywords=nh%C3%A0", vec!["C"]),
        ("q=rust", vec!["B", "A"]),
    ] {
        let (status, list) = app.get(&format!("{POSTS}?{query}")).await;
        assert_eq!(status, StatusCode::OK, "{query}: {list}");
        assert_eq!(names(&list), expected, "{query}");
    }
}

#[tokio::test]
async fn tags_that_cannot_work_are_refused_at_boot() {
    let ctx = context().await;
    for (field, wrong) in [
        (Field::tags("name"), "JSON column"),
        (Field::tags("keywords").sortable(), "sortable"),
        (Field::tags("keywords").only_suggestions(), "needs"),
        (Field::tags("keywords").suggestions(&["a,b"]), "`,`"),
        (Field::json("keywords").suggestions(&["a"]), "only `tags`"),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(posts_resource(field))
            .mount(Router::new(), &ctx)
            .expect_err("mounted");
        assert!(error.to_string().contains(wrong), "{error}");
    }
}
