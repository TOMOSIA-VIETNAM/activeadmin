//! A column of the record a `belongs_to` field points at, shown on this one.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};
use stationmaster::{Action, Field, Resource, Rows, Station};

use crate::support::{context, App};

mod shelves {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "shelves")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i32,
        pub name: String,
        pub floor: i32,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod books {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "books")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i32,
        pub title: String,
        pub shelf_id: i32,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const SHELVES: &str = "/admin/api/resources/shelves";
const BOOKS: &str = "/admin/api/resources/books";

fn shelves() -> Resource {
    Resource::new::<shelves::Entity, shelves::ActiveModel>("shelves", "Shelves")
        .field(Field::text("name"))
        .field(Field::number("floor"))
}

fn books() -> Resource {
    Resource::new::<books::Entity, books::ActiveModel>("books", "Books")
        .field(Field::text("title"))
        .field(Field::belongs_to("shelf_id", "shelves", "name"))
        .field(Field::text("shelf_name").through("shelf_id", "name"))
        .field(Field::number("floor").through("shelf_id", "floor"))
        .exportable()
}

async fn mounted(shelves: Resource, books: Resource) -> App {
    let ctx = context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    ctx.db
        .execute(&schema.create_table_from_entity(shelves::Entity))
        .await
        .unwrap();
    ctx.db
        .execute(&schema.create_table_from_entity(books::Entity))
        .await
        .unwrap();
    let router = Station::new("Test")
        .resource(shelves)
        .resource(books)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

/// Shelves `Fiction` (floor 1) and `Maps` (floor 2), with two books on the
/// first and one on the second.
async fn filled(app: &App) {
    for (name, floor) in [("Fiction", 1), ("Maps", 2)] {
        let (status, body) = app
            .post(SHELVES, json!({ "name": name, "floor": floor }))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
    for (title, shelf) in [("x", 1), ("y", 1), ("z", 2)] {
        let (status, body) = app
            .post(BOOKS, json!({ "title": title, "shelf_id": shelf }))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
}

fn shelf_of(row: &Value) -> String {
    format!(
        "{}:{}",
        row["shelf_name"].as_str().unwrap_or("-"),
        row["floor"]
    )
}

#[tokio::test]
async fn shows_a_column_of_the_linked_record() {
    let app = mounted(shelves(), books()).await;
    filled(&app).await;

    let (status, list) = app.get(BOOKS).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let seen: Vec<String> = list["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(shelf_of)
        .collect();
    assert_eq!(seen, ["Maps:2", "Fiction:1", "Fiction:1"]);

    // It follows the other record, as the book isn't what holds it.
    app.patch(&format!("{SHELVES}/1"), json!({ "name": "Novels" }))
        .await;
    let one = app.get(&format!("{BOOKS}/1")).await.1;
    assert_eq!(shelf_of(&one), "Novels:1", "{one}");

    // The reply to a save has it too.
    let (_, saved) = app
        .patch(&format!("{BOOKS}/3"), json!({ "title": "w" }))
        .await;
    assert_eq!(shelf_of(&saved), "Maps:2", "{saved}");

    let (status, _, body) = app
        .raw("GET", &format!("{BOOKS}/export"), "admin", Vec::new())
        .await;
    assert_eq!(status, StatusCode::OK);
    let text = String::from_utf8(body).unwrap();
    assert!(text.contains("Novels"), "{text}");
}

#[tokio::test]
async fn is_not_a_column_to_write() {
    let app = mounted(shelves(), books()).await;
    filled(&app).await;
    let _ = app
        .patch(
            &format!("{BOOKS}/1"),
            json!({ "shelf_name": "Hacked", "floor": 9 }),
        )
        .await;
    let shelf = app.get(&format!("{SHELVES}/1")).await.1;
    assert_eq!(shelf["name"], "Fiction", "{shelf}");
    assert_eq!(shelf["floor"], 1, "{shelf}");
}

#[tokio::test]
async fn shows_nothing_of_a_record_the_user_may_not_reach() {
    let restricted = Arc::new(AtomicBool::new(false));
    let flag = restricted.clone();
    let upstairs = shelves().rows(move |_, _| {
        let narrow = flag.load(Ordering::SeqCst);
        async move {
            if narrow {
                Rows::Where(Condition::all().add(shelves::Column::Floor.gt(1)))
            } else {
                Rows::All
            }
        }
    });
    let app = mounted(upstairs, books()).await;
    filled(&app).await;
    restricted.store(true, Ordering::SeqCst);

    let (_, list) = app.get(BOOKS).await;
    let seen: Vec<String> = list["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(shelf_of)
        .collect();
    assert_eq!(seen, ["Maps:2", "-:null", "-:null"]);
}

#[tokio::test]
async fn is_left_out_for_those_who_may_not_read_the_other_resource() {
    let closed = Arc::new(AtomicBool::new(false));
    let flag = closed.clone();
    let app = mounted(
        shelves().authorize(move |_, _, action| {
            let shut = flag.load(Ordering::SeqCst);
            async move { !(shut && action == Action::Read) }
        }),
        books(),
    )
    .await;
    filled(&app).await;
    let open = app.get(&format!("{BOOKS}/1")).await.1;
    assert_eq!(shelf_of(&open), "Fiction:1", "{open}");

    closed.store(true, Ordering::SeqCst);
    let row = app.get(&format!("{BOOKS}/1")).await.1;
    assert!(row.get("shelf_name").is_none(), "{row}");
    assert!(row.get("floor").is_none(), "{row}");
    assert_eq!(row["title"], "x");
    let meta = app.get("/admin/api/meta").await.1;
    let keys: Vec<&str> = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "books")
        .unwrap()["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["title", "shelf_id"]);
}

#[tokio::test]
async fn is_left_out_for_those_who_may_not_see_the_column() {
    let hide = Arc::new(AtomicBool::new(false));
    let hidden = hide.clone();
    let secret = Resource::new::<shelves::Entity, shelves::ActiveModel>("shelves", "Shelves")
        .field(Field::text("name"))
        .field(Field::number("floor").visible_if(move |_, _| {
            let seen = !hidden.load(Ordering::SeqCst);
            async move { seen }
        }));
    let app = mounted(secret, books()).await;
    filled(&app).await;
    hide.store(true, Ordering::SeqCst);
    let row = app.get(&format!("{BOOKS}/1")).await.1;
    assert_eq!(row["shelf_name"], "Fiction", "{row}");
    assert!(row.get("floor").is_none(), "{row}");
}

#[tokio::test]
async fn refuses_what_cannot_be_followed() {
    let ctx = context().await;
    let plain = || {
        Resource::new::<books::Entity, books::ActiveModel>("books", "Books")
            .field(Field::text("title"))
            .field(Field::belongs_to("shelf_id", "shelves", "name"))
    };
    for (resource, said) in [
        (
            plain().field(Field::text("x").through("title", "name")),
            "isn't a `belongs_to`",
        ),
        (
            plain().field(Field::text("x").through("nothing", "name")),
            "isn't a `belongs_to`",
        ),
        (
            plain().field(Field::text("x").through("shelf_id", "missing")),
            "declare a field `missing`",
        ),
        (
            plain().field(Field::text("title").through("shelf_id", "name")),
            "hide",
        ),
        (
            plain().field(Field::text("x").through("shelf_id", "name").sortable()),
            "can't be sorted",
        ),
        (
            plain().field(Field::text("x").through("shelf_id", "name").searchable()),
            "can't be sorted",
        ),
    ] {
        let refused = Station::new("Test")
            .resource(shelves())
            .resource(resource)
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains(said), "{refused}");
    }
}
