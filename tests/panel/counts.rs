//! Counts and sums of the records pointing at one.

use activeadmin::Mount;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use activeadmin::{Action, ActiveAdmin, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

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
        pub parent_id: Option<i32>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod books {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "books")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i32,
        pub title: String,
        pub shelf_id: i32,
        pub pages: i32,
        pub weight: f64,
        pub deleted_at: Option<DateTimeWithTimeZone>,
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
        .field(Field::count("books", "books", "shelf_id").sortable())
        .field(Field::sum("pages", "books", "shelf_id", "pages").sortable())
        .field(Field::sum("weight", "books", "shelf_id", "weight"))
        .exportable()
}

fn books() -> Resource {
    Resource::new::<books::Entity, books::ActiveModel>("books", "Books")
        .field(Field::text("title"))
        .field(Field::belongs_to("shelf_id", "shelves", "name").filterable())
        .field(Field::number("pages"))
        .field(Field::number("weight"))
        .soft_delete("deleted_at")
}

/// Shelves `A` to `C`, holding two books, none and one.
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
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(shelves)
        .resource(books)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

async fn filled(app: &App) {
    for name in ["A", "B", "C"] {
        let (status, body) = app.post(SHELVES, json!({ "name": name })).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
    for (title, shelf, pages) in [("x", 1, 10), ("y", 1, 20), ("z", 3, 100)] {
        let book = json!({ "title": title, "shelf_id": shelf, "pages": pages, "weight": 0.5 });
        let (status, body) = app.post(BOOKS, book).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
    }
}

/// Each shelf as `name:books:pages`, in the list's order.
async fn listed(app: &App, query: &str) -> Vec<String> {
    let (status, list) = app.get(&format!("{SHELVES}{query}")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let rows = list["rows"].as_array().unwrap();
    rows.iter()
        .map(|r| {
            format!(
                "{}:{}:{}",
                r["name"].as_str().unwrap(),
                r["books"],
                r["pages"]
            )
        })
        .collect()
}

#[tokio::test]
async fn counts_and_adds_up_what_points_at_each_record() {
    let app = mounted(shelves(), books()).await;
    filled(&app).await;

    assert_eq!(
        listed(&app, "?sort=-books").await,
        ["A:2:30", "C:1:100", "B:0:0"]
    );
    assert_eq!(
        listed(&app, "?sort=pages").await,
        ["B:0:0", "A:2:30", "C:1:100"]
    );
    let one = app.get(&format!("{SHELVES}/1")).await.1;
    assert_eq!(one["books"], 2, "{one}");
    assert_eq!(one["weight"], json!(1.0), "{one}");
    let text = csv_of(&app).await;
    assert!(text.contains("2,30,1"), "{text}");

    // In the trash, a book no longer counts.
    app.delete(&format!("{BOOKS}/1")).await;
    assert_eq!(
        listed(&app, "?sort=-pages").await,
        ["C:1:100", "A:1:20", "B:0:0"]
    );

    let meta = app.get("/admin/api/meta").await.1;
    let field = &meta["resources"][0]["fields"][1];
    assert_eq!(field["on_form"], false, "{field}");
    assert_eq!(
        field["tally"],
        json!({ "resource": "books", "key": "shelf_id", "to": "list" }),
    );
}

async fn csv_of(app: &App) -> String {
    let (status, _, body) = app
        .raw(
            "GET",
            &format!("{SHELVES}/export?sort=-books"),
            "admin",
            Vec::new(),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    String::from_utf8(body).unwrap()
}

#[tokio::test]
async fn counts_only_what_the_user_may_reach() {
    let short = books()
        .rows(|_, _| async { Rows::Where(Condition::all().add(books::Column::Pages.lt(50))) });
    let app = mounted(shelves(), short).await;
    // The long book is written past the rule.
    for name in ["A", "B", "C"] {
        app.post(SHELVES, json!({ "name": name })).await;
    }
    for (title, shelf, pages) in [("x", 1, 10), ("y", 1, 20)] {
        app.post(
            BOOKS,
            json!({ "title": title, "shelf_id": shelf, "pages": pages, "weight": 1 }),
        )
        .await;
    }
    let (status, _) = app
        .post(
            BOOKS,
            json!({ "title": "z", "shelf_id": 3, "pages": 100, "weight": 1 }),
        )
        .await;
    assert_ne!(status, StatusCode::CREATED);
    assert_eq!(
        listed(&app, "?sort=-books").await,
        ["A:2:30", "C:0:0", "B:0:0"]
    );
}

#[tokio::test]
async fn is_left_out_for_those_who_may_not_see_what_it_is_made_of() {
    // Nobody may read books.
    let app = mounted(
        shelves(),
        books().authorize(|_, _, action| async move { action != Action::Read }),
    )
    .await;
    app.post(SHELVES, json!({ "name": "A" })).await;
    let row = app.get(&format!("{SHELVES}/1")).await.1;
    assert!(row.get("books").is_none(), "{row}");
    assert!(row.get("pages").is_none(), "{row}");
    let meta = app.get("/admin/api/meta").await.1;
    let fields = meta["resources"][0]["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 1, "{meta}");

    // Pages are hidden, so their sum is, but not the count.
    let hide = Arc::new(AtomicBool::new(false));
    let hidden = hide.clone();
    let secret = Resource::new::<books::Entity, books::ActiveModel>("books", "Books")
        .field(Field::text("title"))
        .field(Field::belongs_to("shelf_id", "shelves", "name"))
        .field(Field::number("pages").visible_if(move |_, _| {
            let seen = !hidden.load(Ordering::SeqCst);
            async move { seen }
        }))
        .field(Field::number("weight"));
    let app = mounted(shelves(), secret).await;
    filled(&app).await;
    hide.store(true, Ordering::SeqCst);
    let row = app.get(&format!("{SHELVES}/1")).await.1;
    assert_eq!(row["books"], 2, "{row}");
    assert_eq!(row.get("pages"), None::<&Value>, "{row}");
}

#[tokio::test]
async fn refuses_figures_that_cannot_be_worked_out() {
    let ctx = context().await;
    let tree = || {
        Resource::new::<shelves::Entity, shelves::ActiveModel>("shelves", "Shelves")
            .field(Field::text("name"))
            .field(Field::belongs_to("parent_id", "shelves", "name"))
    };
    for (resource, said) in [
        (
            shelves().field(Field::count("x", "nothing", "shelf_id")),
            "nothing",
        ),
        (
            shelves().field(Field::count("x", "books", "title")),
            "pointing back",
        ),
        (
            shelves().field(Field::sum("x", "books", "shelf_id", "title")),
            "integer or float",
        ),
        (
            shelves().field(Field::count("x", "books", "shelf_id").searchable()),
            "searched",
        ),
        (
            tree().field(Field::count("x", "shelves", "parent_id").sortable()),
            "its own table",
        ),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(books())
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains(said), "{refused}");
    }
    // Unsorted, a resource may count its own.
    let _mounted = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(tree().field(Field::count("x", "shelves", "parent_id")))
        .mount(Router::new(), &ctx)
        .unwrap();
}

#[tokio::test]
async fn leads_to_the_record_when_the_list_cannot_be_filtered() {
    let unfiltered = || {
        Resource::new::<books::Entity, books::ActiveModel>("books", "Books")
            .field(Field::text("title"))
            .field(Field::belongs_to("shelf_id", "shelves", "name"))
    };
    for (shelves, to) in [
        (shelves().has_many("books", "shelf_id"), json!("record")),
        (shelves(), Value::Null),
    ] {
        let app = mounted(shelves, unfiltered()).await;
        let meta = app.get("/admin/api/meta").await.1;
        let field = &meta["resources"][0]["fields"][1];
        assert_eq!(field["tally"]["to"], to, "{field}");
    }
}
