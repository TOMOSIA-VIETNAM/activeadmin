//! A search engine of the app's answering the search box.

use activeadmin::Mount;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use activeadmin::{ActiveAdmin, Field, Id, Resource, Rows, SearchRequest, SourceColumn};
use axum::{http::StatusCode, Router};
use sea_orm::{
    prelude::Uuid, ActiveModelTrait, ColumnTrait, ColumnType, Condition, ConnectionTrait,
    DbBackend, Schema, Set,
};
use serde_json::{json, Value};

use crate::support::{
    app_with, categories, context, csv, names, products, App, CATEGORIES, PRODUCTS,
};

mod gadgets {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "gadgets")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub name: String,
        pub deleted_at: Option<DateTimeWithTimeZone>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// Stands for Meilisearch: answers with the ids it was given, and keeps what it
/// was asked.
#[derive(Clone, Default)]
struct Engine {
    ids: Arc<Mutex<Vec<Id>>>,
    asked: Arc<Mutex<Vec<SearchRequest>>>,
}

impl Engine {
    fn finds(&self, ids: &[i64]) {
        *self.ids.lock().unwrap() = ids.iter().copied().map(Id::from).collect();
    }

    fn calls(&self) -> usize {
        self.asked.lock().unwrap().len()
    }

    fn answering(&self, resource: Resource) -> Resource {
        let engine = self.clone();
        resource.search_ids(move |_, request| {
            engine.asked.lock().unwrap().push(request);
            let ids = engine.ids.lock().unwrap().clone();
            async move { Ok::<_, String>(ids) }
        })
    }
}

fn plain() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .title("name")
        .field(Field::text("name").sortable())
        .field(Field::number("price").sortable())
        .field(
            Field::select("status", &[("draft", "Draft"), ("published", "Published")])
                .filterable()
                .facets(),
        )
        .field(Field::number("category_id").filterable())
        .field(Field::datetime("created_at").label("Created"))
        .exportable()
}

/// Products `a` to `e`, ids 1 to 5, priced by id. `b` and `d` are published.
async fn app(resource: Resource) -> App {
    let app = app_with(resource).await;
    for (price, name) in (1..).zip(["a", "b", "c", "d", "e"]) {
        let status = if price % 2 == 0 { "published" } else { "draft" };
        let item = json!({ "name": name, "price": price, "status": status });
        let (code, row) = app.post(PRODUCTS, item).await;
        assert_eq!(code, StatusCode::CREATED, "{row}");
    }
    app
}

async fn list(app: &App, query: &str) -> Value {
    let (status, list) = app.get(&format!("{PRODUCTS}?{query}")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    list
}

#[tokio::test]
async fn keeps_the_engines_order_across_pages_until_a_column_is_chosen() {
    let engine = Engine::default();
    let app = app(engine.answering(plain()).per_page(2)).await;
    engine.finds(&[3, 1, 5, 2]);

    for (page, expected) in [(1, ["c", "a"]), (2, ["e", "b"])] {
        let found = list(&app, &format!("q=x&page={page}")).await;
        assert_eq!(names(&found), expected, "page {page}");
        assert_eq!(found["total"], 4);
    }
    let by_price = list(&app, "q=x&sort=-price").await;
    assert_eq!(names(&by_price), ["e", "c"]);
    // A column that can't be sorted by is no choice.
    let unknown = list(&app, "q=x&sort=status").await;
    assert_eq!(names(&unknown), ["c", "a"]);
    assert_eq!(csv(&app, "?q=x").await.0, StatusCode::OK);
    let exported = csv(&app, "?q=x").await.1;
    let order: Vec<_> = exported
        .lines()
        .skip(1)
        .map(|line| line.split(',').next().unwrap())
        .collect();
    assert_eq!(order, ["3", "1", "5", "2"], "{exported}");
}

#[tokio::test]
async fn an_empty_search_box_does_not_ask() {
    let engine = Engine::default();
    let app = app(engine.answering(plain())).await;
    for query in ["", "q=", "q=%20%20"] {
        assert_eq!(list(&app, query).await["total"], 5, "{query}");
    }
    assert_eq!(csv(&app, "").await.0, StatusCode::OK);
    app.get("/admin/api/search?q=").await;
    assert_eq!(engine.calls(), 0);
}

#[tokio::test]
async fn never_widens_what_may_be_seen() {
    let engine = Engine::default();
    let resource = engine
        .answering(plain())
        .list_where(|| Condition::all().add(products::Column::Name.ne("e")))
        .scope("cheap", "Cheap", || {
            Condition::all().add(products::Column::Price.lt(3))
        })
        .rows(|_, pid| async move {
            if pid == "admin" {
                Rows::All
            } else {
                Condition::all()
                    .add(products::Column::Status.eq("draft"))
                    .into()
            }
        });
    let app = app(resource).await;
    engine.finds(&[2, 99, 5, 1, 1, 3, -4]);

    let found = list(&app, "q=x").await;
    assert_eq!(names(&found), ["b", "a", "c"]);
    assert_eq!(found["total"], 3);
    let (_, theirs) = app.staff("GET", &format!("{PRODUCTS}?q=x"), None).await;
    assert_eq!(names(&theirs), ["a", "c"]);
    assert_eq!(names(&list(&app, "q=x&scope=cheap").await), ["b", "a"]);
    assert_eq!(names(&list(&app, "q=x&f.status=published").await), ["b"]);
    let (_, _, file) = app
        .raw(
            "GET",
            &format!("{PRODUCTS}/export?q=x"),
            "staff",
            Vec::new(),
        )
        .await;
    assert_eq!(String::from_utf8(file).unwrap().lines().count(), 3);

    // Ids of another type are ignored, and nothing found is no rows.
    *engine.ids.lock().unwrap() = vec![Id::from(Uuid::new_v4())];
    assert_eq!(list(&app, "q=x").await["total"], 0);
    engine.finds(&[]);
    assert_eq!(list(&app, "q=x").await["total"], 0);
}

#[tokio::test]
async fn asks_once_for_a_page_its_counts_and_facets() {
    let engine = Engine::default();
    let resource = engine
        .answering(plain())
        .scope("cheap", "Cheap", || {
            Condition::all().add(products::Column::Price.lt(3))
        })
        .count_scopes();
    let app = app(resource).await;
    engine.finds(&[2, 3]);

    let found = list(&app, "q=%20x%20").await;
    assert_eq!(found["scope_counts"], json!({ "": 2, "cheap": 1 }));
    assert_eq!(engine.calls(), 1);
    let (status, facets) = app.get(&format!("{PRODUCTS}/facets?q=x")).await;
    assert_eq!(status, StatusCode::OK, "{facets}");
    assert_eq!(facets["status"], json!({ "draft": 1, "published": 1 }));
    assert_eq!(engine.calls(), 2);

    let asked = engine.asked.lock().unwrap()[0].clone();
    assert_eq!(
        (asked.text.as_str(), asked.user_pid.as_str(), asked.tenant),
        ("x", "admin", None)
    );
    assert_eq!(asked.limit, 1000);
}

#[tokio::test]
async fn takes_no_more_than_the_limit() {
    let engine = Engine::default();
    let app = app(engine.answering(plain())).await;
    // 998 ids of nothing, then `a` and `b`, then one over the limit.
    let mut ids: Vec<i64> = (1000..1998).collect();
    ids.extend([1, 2, 3]);
    engine.finds(&ids);
    assert_eq!(names(&list(&app, "q=x").await), ["a", "b"]);
}

#[tokio::test]
async fn narrows_the_date_hierarchy_too() {
    let engine = Engine::default();
    let app = app(engine.answering(plain()).date_hierarchy("created_at")).await;
    engine.finds(&[1, 4]);
    let (status, found) = app.get(&format!("{PRODUCTS}/date_hierarchy?q=x")).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    assert_eq!(found["items"][0]["count"], 2, "{found}");
}

#[tokio::test]
async fn searches_uuid_records_and_their_trash() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(gadgets::Entity);
    ctx.db.execute(&table).await.unwrap();
    let ids: Vec<Uuid> = (0..3).map(|_| Uuid::new_v4()).collect();
    for (id, name) in ids.iter().zip(["one", "two", "gone"]) {
        gadgets::ActiveModel {
            id: Set(*id),
            name: Set(name.to_string()),
            deleted_at: Set((name == "gone").then(|| chrono::Utc::now().into())),
        }
        .insert(&ctx.db)
        .await
        .unwrap();
    }
    let found: Vec<Id> = [ids[2], ids[1], ids[0]].map(Id::from).to_vec();
    let resource = Resource::new::<gadgets::Entity, gadgets::ActiveModel>("gadgets", "Gadgets")
        .title("name")
        .field(Field::text("name"))
        .soft_delete("deleted_at")
        .search_ids(move |_, _| {
            let mut found = found.clone();
            // Of the wrong type here.
            found.insert(0, Id::from(1));
            async move { Ok::<_, String>(found) }
        });
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };

    let url = "/admin/api/resources/gadgets?q=x";
    let (status, list) = app.get(url).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["two", "one"]);
    let (_, trash) = app.get(&format!("{url}&trashed=1")).await;
    assert_eq!(names(&trash), ["gone"]);
    let (_, everywhere) = app.get("/admin/api/search?q=x").await;
    assert_eq!(everywhere[0]["results"][0]["title"], "two", "{everywhere}");
    assert_eq!(everywhere[0]["results"][1]["title"], "one");
}

#[tokio::test]
async fn a_failing_engine_says_so_and_nothing_more() {
    let broken = plain().search_ids(|_, request| async move {
        if request.text == "slow" {
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
        Err::<Vec<Id>, _>("key sk-secret refused by 10.0.0.7")
    });
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(broken.search_timeout(Duration::from_millis(20)))
        .resource(
            Resource::new::<categories::Entity, categories::ActiveModel>(
                "categories",
                "Categories",
            )
            .field(Field::text("name").searchable()),
        )
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    app.post(CATEGORIES, json!({ "name": "Box 1" })).await;
    let message = "Search is temporarily unavailable. Try again later, \
                   or clear the search to see all records.";

    for url in [
        format!("{PRODUCTS}?q=x"),
        format!("{PRODUCTS}?q=slow"),
        format!("{PRODUCTS}/facets?q=x"),
        format!("{PRODUCTS}/export?q=x"),
    ] {
        let (status, body) = app.get(&url).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{url} {body}");
        assert_eq!(body, json!({ "message": message }), "{url}");
    }
    assert_eq!(app.get(PRODUCTS).await.0, StatusCode::OK);

    // The other resources are still searched.
    let (status, found) = app.get("/admin/api/search?q=1").await;
    assert_eq!(status, StatusCode::OK, "{found}");
    assert_eq!(found[0]["resource"], "products");
    assert_eq!(found[0]["error"], message);
    assert_eq!(found[0]["results"], json!([]));
    assert_eq!(found[1]["resource"], "categories");
    assert_eq!(found[1]["results"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn mount_refuses_what_makes_no_sense() {
    let ctx = context().await;
    let engine = Engine::default();
    let cases = [
        (
            engine.answering(plain()).search_with(|_| Condition::all()),
            "`search_with` can't be combined with `search_ids`",
        ),
        (
            engine
                .answering(plain())
                .field(Field::textarea("description").searchable()),
            "field `description` is `searchable`",
        ),
        (
            engine.answering(plain()).search_timeout(Duration::ZERO),
            "`search_timeout` must be more than zero",
        ),
        (
            plain().search_timeout(Duration::from_secs(1)),
            "`search_timeout` needs `search_ids`",
        ),
        (
            engine.answering(
                Resource::singleton::<products::Entity, products::ActiveModel>(
                    "products", "Settings",
                ),
            ),
            "`search_ids` requires a resource list",
        ),
        (
            engine.answering(Resource::array(
                "customers",
                "Customers",
                vec![SourceColumn {
                    name: "id".into(),
                    kind: ColumnType::BigInteger,
                    nullable: false,
                }],
                Vec::new(),
            )),
            "custom sources cannot use",
        ),
    ];
    for (resource, expected) in cases {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .expect_err(expected)
            .to_string();
        assert!(refused.contains(expected), "{refused}");
    }
}
