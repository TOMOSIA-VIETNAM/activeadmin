//! Tables whose ids are strings, against an in-memory SQLite database.

use activeadmin::Mount;
use std::{
    fmt::Write as _,
    sync::{Arc, Mutex},
};

use activeadmin::{ActiveAdmin, CustomAction, Field, Id, Resource, Sqids};
use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    Router,
};
use loco_rs::{app::AppContext, auth::jwt::JWT, tests_cfg::app::get_app_context};
use sea_orm::{
    ColumnTrait, ConnectOptions, ConnectionTrait, Database, DbBackend, EntityTrait, QueryFilter,
    Schema,
};
use serde_json::{json, Value};
use tower::ServiceExt;

mod products {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "products")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub name: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod items {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "items")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub note: String,
        pub product_id: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// A history whose `subject_id` holds only numbers.
mod old_changes {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "old_changes")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub subject_table: String,
        pub subject_id: i64,
        pub action: String,
        pub user_pid: String,
        pub changes: Option<Json>,
        pub created_at: DateTimeUtc,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const SECRET: &str = "c2VjcmV0c2VjcmV0c2VjcmV0c2VjcmV0c2VjcmV0c2VjcmV0";
const PRODUCTS: &str = "/admin/api/resources/products";
const ITEMS: &str = "/admin/api/resources/items";

/// Ids that look like something else, or can't stand in an address as they are.
const AWKWARD: &[&str] = &[
    "007",
    "7",
    "6f1c2a9e-0d8b-4f55-9a53-0a4f3f0f8e11",
    "new",
    "tree",
    "action",
    ".",
    "..",
    "~x",
    "a/b",
    "a,b",
    "100%",
    "%2C",
    "a b?c#d",
    "thẻ",
];

async fn context() -> AppContext {
    let mut options = ConnectOptions::new("sqlite::memory:");
    options.max_connections(1);
    let db = Database::connect(options).await.unwrap();
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(products::Entity),
        schema.create_table_from_entity(items::Entity),
    ] {
        db.execute(&table).await.unwrap();
    }
    let mut ctx = get_app_context().await;
    ctx.db = db;
    ctx.config.auth = Some(
        serde_json::from_value(json!({ "jwt": { "secret": SECRET, "expiration": 3600 } })).unwrap(),
    );
    ctx
}

fn products_resource() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("id"))
        .field(Field::text("name").searchable())
        .has_many("items", "product_id")
        .exportable()
}

fn items_resource() -> Resource {
    Resource::new::<items::Entity, items::ActiveModel>("items", "Items")
        .field(Field::text("note"))
        .field(Field::belongs_to("product_id", "products", "name").filterable_many())
}

struct App(Router);

impl App {
    async fn send(&self, method: &str, url: &str, body: Option<Value>) -> (StatusCode, Value) {
        let token = JWT::new(SECRET)
            .generate_token(3600, "admin".to_string(), serde_json::Map::new())
            .unwrap();
        let request = Request::builder()
            .method(method)
            .uri(url)
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {token}"));
        let body = body.map_or_else(Body::empty, |b| Body::from(b.to_string()));
        let response = self
            .0
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// A body that isn't JSON.
    async fn text(&self, url: &str) -> String {
        let token = JWT::new(SECRET)
            .generate_token(3600, "admin".to_string(), serde_json::Map::new())
            .unwrap();
        let request = Request::builder()
            .uri(url)
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();
        let response = self.0.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{url}");
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    async fn get(&self, url: &str) -> Value {
        let (status, body) = self.send("GET", url, None).await;
        assert_eq!(status, StatusCode::OK, "{url}: {body}");
        body
    }

    async fn make(&self, url: &str, body: Value) {
        let (status, row) = self.send("POST", url, Some(body)).await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
    }
}

fn encoded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'~' || byte == b'.' {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}

/// The address of a product, as the panel writes it.
fn at(id: &str) -> String {
    let escaped = matches!(id, "new" | "tree" | "action" | "." | "..") || id.starts_with('~');
    let id = if escaped {
        format!("~{id}")
    } else {
        id.to_string()
    };
    format!("{PRODUCTS}/{}", encoded(&id))
}

/// The app, and the ids its action was given.
async fn app() -> (App, Arc<Mutex<Vec<Id>>>) {
    let ctx = context().await;
    let given = Arc::new(Mutex::new(Vec::new()));
    let seen = given.clone();
    let check = CustomAction::new("check", "Check", move |ctx, ids| {
        let seen = seen.clone();
        async move {
            let found = products::Entity::find()
                .filter(products::Column::Id.is_in(ids.clone()))
                .all(&ctx.db)
                .await
                .map_err(|e| e.to_string())?;
            seen.lock().unwrap().extend(ids);
            Ok(format!("Checked {}", found.len()))
        }
    });
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().action(check))
        .resource(items_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App(router), given)
}

#[tokio::test]
async fn any_string_is_the_record_it_names() {
    let (app, _) = app().await;
    for id in AWKWARD {
        app.make(PRODUCTS, json!({ "id": id, "name": id })).await;
    }
    for id in AWKWARD {
        let url = at(id);
        let row = app.get(&url).await;
        assert_eq!(row["id"], *id, "{url}");
        assert_eq!(row["name"], *id, "{url}");

        let (status, row) = app
            .send("PATCH", &url, Some(json!({ "name": "seen" })))
            .await;
        assert_eq!(status, StatusCode::OK, "{url}: {row}");
        assert_eq!(row["id"], *id);
    }
    for id in AWKWARD {
        let (status, body) = app.send("DELETE", &at(id), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{id}: {body}");
    }
    assert_eq!(app.get(PRODUCTS).await["total"], 0);
}

#[tokio::test]
async fn an_id_is_typed_once_and_stays() {
    let (app, _) = app().await;
    app.make(PRODUCTS, json!({ "id": "A-1", "name": "Desk" }))
        .await;
    for body in [
        json!({ "name": "No id" }),
        json!({ "id": "", "name": "Empty" }),
        json!({ "id": "A-1", "name": "Taken" }),
        json!({ "id": "x".repeat(255), "name": "Long" }),
        json!({ "id": "a\nb", "name": "Control" }),
    ] {
        let (status, errors) = app.send("POST", PRODUCTS, Some(body.clone())).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}: {errors}");
        assert!(errors["errors"]["id"].is_string(), "{body}: {errors}");
    }
    let (status, errors) = app
        .send("PATCH", &at("A-1"), Some(json!({ "id": "B-2" })))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{errors}");
    assert_eq!(app.get(&at("A-1")).await["name"], "Desk");
}

#[tokio::test]
async fn links_filters_and_choices_keep_strings_as_they_are() {
    let (app, _) = app().await;
    for id in ["007", "7", "a,b"] {
        app.make(PRODUCTS, json!({ "id": id, "name": format!("Name {id}") }))
            .await;
    }
    app.make(ITEMS, json!({ "note": "one", "product_id": "007" }))
        .await;
    app.make(ITEMS, json!({ "note": "two", "product_id": "a,b" }))
        .await;

    let related = app
        .get(&format!("{}/has_many/items/product_id", at("007")))
        .await;
    assert_eq!(related["total"], 1);
    let related = app
        .get(&format!("{}/has_many/items/product_id", at("7")))
        .await;
    assert_eq!(related["total"], 0);

    let picked = encoded("a%2Cb,007");
    let list = app.get(&format!("{ITEMS}?f.product_id={picked}")).await;
    assert_eq!(list["total"], 2, "{list}");
    let named = app
        .get(&format!("{ITEMS}/options/product_id?ids={picked}"))
        .await;
    assert_eq!(named.as_array().unwrap().len(), 2, "{named}");

    let (status, _) = app.send("DELETE", &at("007"), None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = app.send("DELETE", &at("7"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn selections_reach_only_the_records_named() {
    let (app, given) = app().await;
    for id in ["007", "7", "a,b", "a", "b"] {
        app.make(PRODUCTS, json!({ "id": id, "name": id })).await;
    }
    let url = format!("{PRODUCTS}/actions/check");
    let (status, body) = app
        .send("POST", &url, Some(json!({ "ids": ["007", "a,b"] })))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["message"], "Checked 2");
    let ids: Vec<String> = given.lock().unwrap().iter().map(Id::to_string).collect();
    assert_eq!(ids, ["007", "a,b"]);
    assert!(given.lock().unwrap().iter().all(|id| id.as_str().is_some()));

    let (status, body) = app
        .send(
            "POST",
            &format!("{PRODUCTS}/bulk-delete"),
            Some(json!({ "ids": ["007", "a,b"] })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["deleted"], 2);
    let list = app.get(PRODUCTS).await;
    let mut left: Vec<_> = list["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap())
        .collect();
    left.sort_unstable();
    assert_eq!(left, ["7", "a", "b"]);
}

#[tokio::test]
async fn an_export_takes_the_ids_picked_and_has_one_id_column() {
    let (app, _) = app().await;
    for id in ["a,b", "a", "b", "c"] {
        app.make(PRODUCTS, json!({ "id": id, "name": "x" })).await;
    }
    let picked = encoded("a%2Cb,c");
    let csv = app.text(&format!("{PRODUCTS}/export?ids={picked}")).await;
    let lines: Vec<_> = csv.lines().collect();
    assert_eq!(lines.len(), 3, "{csv}");
    assert_eq!(lines[0].matches("ID").count(), 1, "{csv}");
    assert!(csv.contains("\"a,b\""), "{csv}");
}

#[tokio::test]
async fn obfuscated_numbers_leave_string_ids_alone() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .obfuscate_ids(Sqids::default())
        .resource(products_resource())
        .resource(items_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App(router);
    app.make(PRODUCTS, json!({ "id": "7", "name": "Seven" }))
        .await;
    let (status, item) = app
        .send(
            "POST",
            ITEMS,
            Some(json!({ "note": "one", "product_id": "7" })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{item}");
    assert_eq!(item["product_id"], "7", "{item}");
    assert_ne!(item["id"], 1, "{item}");
    assert_eq!(app.get(&at("7")).await["id"], "7");
    let related = app
        .get(&format!("{}/has_many/items/product_id", at("7")))
        .await;
    assert_eq!(related["rows"][0]["product_id"], "7", "{related}");
}

/// A column that ignores case finds `a` when asked for `A`.
#[tokio::test]
async fn another_case_is_another_record() {
    let ctx = context().await;
    for sql in [
        "DROP TABLE products",
        "CREATE TABLE products (id TEXT NOT NULL PRIMARY KEY COLLATE NOCASE, name TEXT NOT NULL)",
        "INSERT INTO products VALUES ('a', 'Lower')",
    ] {
        ctx.db.execute_unprepared(sql).await.unwrap();
    }
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource())
        .resource(items_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App(router);
    for method in ["GET", "PATCH", "DELETE"] {
        let body = (method == "PATCH").then(|| json!({ "name": "Upper" }));
        let (status, body) = app.send(method, &at("A"), body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method}: {body}");
    }
    assert_eq!(app.get(&at("a")).await["name"], "Lower");
}

#[tokio::test]
async fn a_history_made_for_numbers_is_refused_at_boot() {
    let ctx = context().await;
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource())
        .resource(items_resource())
        .history::<old_changes::Entity, old_changes::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .expect_err("mounted");
    assert!(error.to_string().contains("subject_id"), "{error}");
}

/// The panel, the server and the CLI each list the words an id can't be taken
/// for. A new route has to be added to all three.
#[test]
fn every_route_beside_a_record_is_reserved() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap();
    let lists = [
        "activeadmin-core/src/id.rs",
        "activeadmin-ui/frontend/src/lib/ids.ts",
        "activeadmin-cli/src/api.rs",
    ]
    .map(|path| (path, read(path).replace('\'', "\"")));
    let mut routes = String::new();
    let mut folders = vec![root.join("activeadmin-http/src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                routes += &std::fs::read_to_string(path).unwrap();
            }
        }
    }
    let mut found = 0;
    for route in routes.split("\"/resources/{name}/").skip(1) {
        let word = route.split(['/', '"']).next().unwrap();
        if word.starts_with('{') {
            continue;
        }
        found += 1;
        for (path, list) in &lists {
            assert!(
                list.contains(&format!("\"{word}\"")),
                "`{word}` isn't in {path}"
            );
        }
    }
    assert!(found > 10, "the routes moved elsewhere");
}
