//! A column of the record a `belongs_to` field points at, shown on this one.

use activeadmin::Mount;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc,
};

use activeadmin::{Action, ActiveAdmin, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{admin_changes, context, App};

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

/// The shelf's columns can be edited from a book.
fn books() -> Resource {
    Resource::new::<books::Entity, books::ActiveModel>("books", "Books")
        .field(Field::text("title"))
        .field(Field::belongs_to("shelf_id", "shelves", "name"))
        .field(Field::text("shelf_name").through("shelf_id", "name"))
        .field(Field::number("floor").through("shelf_id", "floor"))
        .exportable()
}

/// The same, to be looked at only.
fn books_to_read() -> Resource {
    Resource::new::<books::Entity, books::ActiveModel>("books", "Books")
        .field(Field::text("title"))
        .field(Field::belongs_to("shelf_id", "shelves", "name"))
        .field(
            Field::text("shelf_name")
                .through("shelf_id", "name")
                .readonly(),
        )
        .field(
            Field::number("floor")
                .through("shelf_id", "floor")
                .readonly(),
        )
}

async fn mounted(shelves: Resource, books: Resource) -> App {
    mounted_with(shelves, books, &[]).await
}

/// With a history, and `sql` run on the tables first.
async fn mounted_with(shelves: Resource, books: Resource, sql: &[&str]) -> App {
    let ctx = context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(shelves::Entity),
        schema.create_table_from_entity(books::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    for statement in sql {
        ctx.db.execute_unprepared(statement).await.unwrap();
    }
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(shelves)
        .resource(books)
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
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
async fn is_not_written_when_readonly() {
    let app = mounted(shelves(), books_to_read()).await;
    filled(&app).await;
    let (status, body) = app
        .patch(
            &format!("{BOOKS}/1"),
            json!({ "shelf_name": "Hacked", "floor": 9 }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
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
            Resource::new::<books::Entity, books::ActiveModel>("books", "Books")
                .field(Field::belongs_to("shelf_id", "shelves", "name"))
                .field(Field::text("title").through("shelf_id", "name")),
            "hide",
        ),
        (
            plain().field(
                Field::text("x")
                    .through("shelf_id", "name")
                    .inline_editable(),
            ),
            "can't be edited in the list",
        ),
        (
            plain()
                .field(Field::text("x").through("shelf_id", "name"))
                .save_with(|_| async { Ok(activeadmin::Id::from(1)) }),
            "save_with",
        ),
        (
            plain()
                .field(Field::text("x").through("shelf_id", "name"))
                .bulk_editable(&["x"]),
            "belongs to another record",
        ),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(shelves())
            .resource(resource)
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains(said), "{refused}");
    }
}

/// The shelf of book `id`, as `name:floor`.
async fn shelf(app: &App, id: i32) -> String {
    let row = app.get(&format!("{SHELVES}/{id}")).await.1;
    format!("{}:{}", row["name"].as_str().unwrap(), row["floor"])
}

#[tokio::test]
async fn edits_the_linked_record() {
    let app = mounted(shelves(), books()).await;
    filled(&app).await;

    let (status, saved) = app
        .patch(
            &format!("{BOOKS}/1"),
            json!({ "shelf_name": "Novels", "floor": 5 }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    // The reply, the shelf itself and the other book on it all have it.
    assert_eq!(shelf_of(&saved), "Novels:5", "{saved}");
    assert_eq!(shelf(&app, 1).await, "Novels:5");
    let other = app.get(&format!("{BOOKS}/2")).await.1;
    assert_eq!(shelf_of(&other), "Novels:5", "{other}");
    assert_eq!(shelf(&app, 2).await, "Maps:2");
    // The book's own column goes on as before.
    let (_, saved) = app
        .patch(
            &format!("{BOOKS}/1"),
            json!({ "title": "w", "shelf_name": "Novels" }),
        )
        .await;
    assert_eq!(saved["title"], "w", "{saved}");
}

#[tokio::test]
async fn a_form_sending_everything_back_changes_nothing_else() {
    let saved = Arc::new(AtomicUsize::new(0));
    let counted = saved.clone();
    let counting = shelves().before_save(move |saving| {
        counted.fetch_add(1, Ordering::SeqCst);
        async move { Ok(saving) }
    });
    let app = mounted(counting, books()).await;
    filled(&app).await;
    let before = saved.load(Ordering::SeqCst);

    // The whole book, as a form sends it, replacing it.
    let (status, body) = app
        .put(
            &format!("{BOOKS}/1"),
            json!({ "title": "x2", "shelf_id": 1, "shelf_name": "Fiction", "floor": 1 }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        saved.load(Ordering::SeqCst),
        before,
        "the shelf was saved too"
    );

    // Moving it to another shelf, with what it showed of the old one: that's
    // not an edit of the new shelf.
    let (status, body) = app
        .put(
            &format!("{BOOKS}/1"),
            json!({ "title": "x2", "shelf_id": 2, "shelf_name": "Fiction", "floor": 1 }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(shelf_of(&body), "Maps:2", "{body}");
    assert_eq!(shelf(&app, 2).await, "Maps:2");
    assert_eq!(saved.load(Ordering::SeqCst), before);

    // Leaving it out of a replacement isn't clearing it.
    let (status, body) = app
        .put(
            &format!("{BOOKS}/1"),
            json!({ "title": "x3", "shelf_id": 2 }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(shelf(&app, 2).await, "Maps:2");
}

#[tokio::test]
async fn refuses_to_move_and_edit_the_target_at_once() {
    let app = mounted(shelves(), books()).await;
    filled(&app).await;
    let (status, body) = app
        .patch(
            &format!("{BOOKS}/1"),
            json!({ "shelf_id": 2, "shelf_name": "Elsewhere" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shelf_name"].is_string(), "{body}");
    assert_eq!(shelf(&app, 1).await, "Fiction:1");
    assert_eq!(shelf(&app, 2).await, "Maps:2");
    let book = app.get(&format!("{BOOKS}/1")).await.1;
    assert_eq!(book["shelf_id"], 1, "{book}");
}

#[tokio::test]
async fn holds_the_value_to_the_rules_of_the_other_resource() {
    let strict = Resource::new::<shelves::Entity, shelves::ActiveModel>("shelves", "Shelves")
        .field(Field::text("name").required().min_len(3))
        .field(Field::number("floor"));
    let app = mounted(strict, books()).await;
    filled(&app).await;
    let (status, body) = app
        .patch(&format!("{BOOKS}/1"), json!({ "shelf_name": "ab" }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shelf_name"].is_string(), "{body}");
    assert_eq!(shelf(&app, 1).await, "Fiction:1");
}

#[tokio::test]
async fn saves_both_records_or_neither() {
    // The book's title is unique in the database, which the panel isn't told.
    let app = mounted_with(
        shelves(),
        books(),
        &["CREATE UNIQUE INDEX books_title ON books (title)"],
    )
    .await;
    filled(&app).await;
    let (status, body) = app
        .patch(
            &format!("{BOOKS}/1"),
            json!({ "title": "y", "shelf_name": "Novels" }),
        )
        .await;
    // The database refuses the book after the shelf was written, in the same
    // transaction, so the shelf is back as it was.
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["title"].is_string(), "{body}");
    assert_eq!(shelf(&app, 1).await, "Fiction:1");
    let book = app.get(&format!("{BOOKS}/1")).await.1;
    assert_eq!(book["title"], "x", "{book}");
}

#[tokio::test]
async fn needs_the_right_to_update_the_other_resource() {
    let frozen = Arc::new(AtomicBool::new(false));
    let flag = frozen.clone();
    let app = mounted(
        shelves().authorize(move |_, _, action| {
            let shut = flag.load(Ordering::SeqCst);
            async move { !(shut && action == Action::Update) }
        }),
        books(),
    )
    .await;
    filled(&app).await;
    frozen.store(true, Ordering::SeqCst);

    // It's shown, but isn't offered for editing, and what's sent is let go.
    let meta = app.get("/admin/api/meta").await.1;
    let books_meta = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "books")
        .unwrap();
    let field = books_meta["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "shelf_name")
        .unwrap();
    assert_eq!(field["readonly"], true, "{field}");
    assert_eq!(
        field["through"],
        json!({ "key": "shelf_id", "column": "name" })
    );
    let (status, body) = app
        .patch(&format!("{BOOKS}/1"), json!({ "shelf_name": "Hacked" }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(shelf(&app, 1).await, "Fiction:1");
}

#[tokio::test]
async fn needs_a_record_it_may_reach() {
    let narrowed = Arc::new(AtomicBool::new(false));
    let flag = narrowed.clone();
    let app = mounted(
        shelves().rows(move |_, _| {
            let narrow = flag.load(Ordering::SeqCst);
            async move {
                if narrow {
                    Rows::Where(Condition::all().add(shelves::Column::Floor.gt(1)))
                } else {
                    Rows::All
                }
            }
        }),
        books(),
    )
    .await;
    filled(&app).await;
    narrowed.store(true, Ordering::SeqCst);

    let (status, body) = app
        .patch(&format!("{BOOKS}/1"), json!({ "shelf_name": "Hacked" }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shelf_name"].is_string(), "{body}");
    narrowed.store(false, Ordering::SeqCst);
    assert_eq!(shelf(&app, 1).await, "Fiction:1");
}

#[tokio::test]
async fn a_new_record_has_nothing_to_follow() {
    let app = mounted(shelves(), books()).await;
    filled(&app).await;
    let (status, body) = app
        .post(
            BOOKS,
            json!({ "title": "n", "shelf_id": 1, "shelf_name": "Hacked", "floor": 9 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(shelf_of(&body), "Fiction:1", "{body}");
    assert_eq!(shelf(&app, 1).await, "Fiction:1");
}

#[tokio::test]
async fn is_noted_in_the_history_of_the_record_it_changed() {
    let app = mounted(shelves(), books()).await;
    filled(&app).await;
    // Both fields change the one shelf, which is one change of it.
    app.patch(
        &format!("{BOOKS}/1"),
        json!({ "shelf_name": "Novels", "floor": 3 }),
    )
    .await;

    let of_shelf = app.get(&format!("{SHELVES}/1/history")).await.1;
    let entries = of_shelf.as_array().unwrap();
    assert_eq!(entries.len(), 2, "{of_shelf}");
    let entry = &entries[0];
    assert_eq!(entry["action"], "update", "{of_shelf}");
    assert_eq!(
        entry["changes"],
        json!({ "name": ["Fiction", "Novels"], "floor": [1, 3] })
    );
    // Nothing of the book's changed.
    let of_book = app.get(&format!("{BOOKS}/1/history")).await.1;
    let actions: Vec<&str> = of_book
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert_eq!(actions, ["create"], "{of_book}");
}

#[tokio::test]
async fn refuses_to_edit_what_is_not_a_column_there() {
    let ctx = context().await;
    let shelves = shelves().field(Field::computed("tall", |row| {
        (row["floor"].as_i64() > Some(1)).into()
    }));
    let books = |field: Field| {
        Resource::new::<books::Entity, books::ActiveModel>("books", "Books")
            .field(Field::text("title"))
            .field(Field::belongs_to("shelf_id", "shelves", "name"))
            .field(field)
    };
    let refused = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(shelves.clone())
        .resource(books(Field::boolean("x").through("shelf_id", "tall")))
        .mount(Router::new(), &ctx)
        .expect_err("mounted")
        .to_string();
    assert!(refused.contains("isn't a column"), "{refused}");
    for ask in [
        Field::boolean("x").through("shelf_id", "tall").sortable(),
        Field::boolean("x").through("shelf_id", "tall").filterable(),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(shelves.clone())
            .resource(books(ask.readonly()))
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(
            refused.contains("can't be sorted, searched or filtered"),
            "{refused}"
        );
    }
    // To look at, it may be anything the other resource shows.
    let _mounted = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(shelves)
        .resource(books(
            Field::boolean("x").through("shelf_id", "tall").readonly(),
        ))
        .mount(Router::new(), &ctx)
        .unwrap();
}

/// Books whose shelf can be ordered by, searched and filtered on.
fn books_to_find() -> Resource {
    Resource::new::<books::Entity, books::ActiveModel>("books", "Books")
        .field(Field::text("title").searchable().sortable())
        .field(Field::belongs_to("shelf_id", "shelves", "name"))
        .field(
            Field::text("shelf_name")
                .through("shelf_id", "name")
                .readonly()
                .sortable()
                .searchable()
                .searchable_individually()
                .filterable(),
        )
        .field(
            Field::number("floor")
                .through("shelf_id", "floor")
                .readonly()
                .sortable()
                .filterable(),
        )
}

/// The titles on a page of the list, in its order.
async fn titles(app: &App, query: &str) -> Vec<String> {
    let (status, list) = app.get(&format!("{BOOKS}{query}")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    list["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["title"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn orders_by_a_column_of_the_linked_record() {
    let app = mounted(shelves(), books_to_find()).await;
    filled(&app).await;
    // Equal values keep the order of the direction asked for.
    assert_eq!(titles(&app, "?sort=shelf_name").await, ["x", "y", "z"]);
    assert_eq!(titles(&app, "?sort=-shelf_name").await, ["z", "y", "x"]);
    assert_eq!(titles(&app, "?sort=-floor").await, ["z", "y", "x"]);
    assert_eq!(titles(&app, "?sort=floor").await, ["x", "y", "z"]);
}

#[tokio::test]
async fn filters_by_a_column_of_the_linked_record() {
    let app = mounted(shelves(), books_to_find()).await;
    filled(&app).await;
    assert_eq!(titles(&app, "?f.shelf_name=map").await, ["z"]);
    assert_eq!(titles(&app, "?f.floor.from=2").await, ["z"]);
    assert_eq!(titles(&app, "?f.floor.to=1").await, ["y", "x"]);
    assert_eq!(titles(&app, "?s.shelf_name=fic").await, ["y", "x"]);
    // Together with a filter of the book's own, and with ordering.
    assert_eq!(
        titles(&app, "?f.shelf_name=fic&q=y&sort=-floor").await,
        ["y"]
    );
    // The count follows.
    let (_, list) = app.get(&format!("{BOOKS}?f.floor.from=2")).await;
    assert_eq!(list["total"], 1, "{list}");
}

#[tokio::test]
async fn searches_a_column_of_the_linked_record() {
    let app = mounted(shelves(), books_to_find()).await;
    filled(&app).await;
    // What's typed is looked for in the title and the shelf's name alike.
    assert_eq!(titles(&app, "?q=fic").await, ["y", "x"]);
    assert_eq!(titles(&app, "?q=maps").await, ["z"]);
    assert_eq!(titles(&app, "?q=x").await, ["x"]);
    assert!(titles(&app, "?q=nothing").await.is_empty());
}

#[tokio::test]
async fn asks_only_of_records_the_user_may_reach() {
    let narrowed = Arc::new(AtomicBool::new(false));
    let flag = narrowed.clone();
    let app = mounted(
        shelves().rows(move |_, _| {
            let narrow = flag.load(Ordering::SeqCst);
            async move {
                if narrow {
                    Rows::Where(Condition::all().add(shelves::Column::Floor.gt(1)))
                } else {
                    Rows::All
                }
            }
        }),
        books_to_find(),
    )
    .await;
    filled(&app).await;
    narrowed.store(true, Ordering::SeqCst);

    // A shelf out of reach is as good as none: nothing to find, or sort by.
    assert!(titles(&app, "?f.shelf_name=fic").await.is_empty());
    assert!(titles(&app, "?q=fic").await.is_empty());
    assert_eq!(titles(&app, "?q=maps").await, ["z"]);
    assert_eq!(titles(&app, "?sort=-floor").await[0], "z");
}

#[tokio::test]
async fn cannot_ask_for_what_the_user_may_not_see() {
    let hidden = Arc::new(AtomicBool::new(false));
    let flag = hidden.clone();
    let secret = Resource::new::<shelves::Entity, shelves::ActiveModel>("shelves", "Shelves")
        .field(Field::text("name").visible_if(move |_, _| {
            let seen = !flag.load(Ordering::SeqCst);
            async move { seen }
        }))
        .field(Field::number("floor"));
    let app = mounted(secret, books_to_find()).await;
    filled(&app).await;
    hidden.store(true, Ordering::SeqCst);

    let (status, body) = app.get(&format!("{BOOKS}?f.shelf_name=fic")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    // Searching doesn't reach what it can't see.
    assert!(titles(&app, "?q=fic").await.is_empty());
    // Nor does the sort, which is let go.
    assert_eq!(titles(&app, "?sort=-shelf_name").await.len(), 3);
}
