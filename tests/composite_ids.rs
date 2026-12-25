//! Tables keyed by several columns, against an in-memory SQLite database.

use activeadmin::Mount;
use std::{
    fmt::Write as _,
    sync::{Arc, Mutex},
};

use activeadmin::{
    Action, ActiveAdmin, CustomAction, Field, Id, Nested, Pagination, Resource, SourceColumn, Sqids,
};
use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    Router,
};
use loco_rs::{app::AppContext, auth::jwt::JWT, tests_cfg::app::get_app_context};
use sea_orm::{
    sea_query::ColumnType, ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition,
    ConnectOptions, ConnectionTrait, Database, DbBackend, EntityTrait, Schema,
};
use serde_json::{json, Value};
use tower::ServiceExt;

mod orders {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "orders")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod order_items {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "order_items")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub order_id: i64,
        #[sea_orm(primary_key, auto_increment = false)]
        pub line_no: i32,
        pub note: String,
        pub memo: Option<String>,
        #[sea_orm(default_value = false)]
        pub done: bool,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod stock {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "stock")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub sku: String,
        #[sea_orm(primary_key, auto_increment = false)]
        pub batch: Uuid,
        pub qty: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod changes {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "changes")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub subject_table: String,
        pub subject_id: String,
        pub action: String,
        pub user_pid: String,
        pub changes: Option<Json>,
        #[sea_orm(default_expr = "Expr::current_timestamp()")]
        pub created_at: DateTimeUtc,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const SECRET: &str = "c2VjcmV0c2VjcmV0c2VjcmV0c2VjcmV0c2VjcmV0c2VjcmV0";
const ITEMS: &str = "/admin/api/resources/items";
const ORDERS: &str = "/admin/api/resources/orders";
const STOCK: &str = "/admin/api/resources/stock";
const BATCH: &str = "6f1c2a9e-0d8b-4f55-9a53-0a4f3f0f8e11";

async fn context() -> AppContext {
    let mut options = ConnectOptions::new("sqlite::memory:");
    options.max_connections(1);
    let db = Database::connect(options).await.unwrap();
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(orders::Entity),
        schema.create_table_from_entity(order_items::Entity),
        schema.create_table_from_entity(stock::Entity),
        schema.create_table_from_entity(changes::Entity),
    ] {
        db.execute(&table).await.unwrap();
    }
    db.execute_unprepared("INSERT INTO orders VALUES (1, 'One'), (2, 'Two'), (10, 'Ten')")
        .await
        .unwrap();
    let mut ctx = get_app_context().await;
    ctx.db = db;
    ctx.config.auth = Some(
        serde_json::from_value(json!({ "jwt": { "secret": SECRET, "expiration": 3600 } })).unwrap(),
    );
    ctx
}

fn plain_items() -> Resource {
    Resource::new::<order_items::Entity, order_items::ActiveModel>("items", "Items")
}

fn keyed_items() -> Resource {
    plain_items().primary_key(("order_id", "line_no"))
}

fn items_resource() -> Resource {
    keyed_items()
        .field(Field::belongs_to("order_id", "orders", "name").filterable())
        .field(Field::number("line_no").sortable())
        .field(Field::text("note").searchable().sortable())
        .field(Field::boolean("done"))
        .bulk_editable(&["done"])
        .exportable()
}

fn orders_resource() -> Resource {
    Resource::new::<orders::Entity, orders::ActiveModel>("orders", "Orders")
        .field(Field::text("name").searchable())
        .field(Field::count("items_count", "items", "order_id"))
        .has_many("items", "order_id")
}

fn stock_resource() -> Resource {
    Resource::new::<stock::Entity, stock::ActiveModel>("stock", "Stock")
        .primary_key(["sku", "batch"])
        .field(Field::text("sku").searchable())
        .field(Field::text("batch"))
        .field(Field::number("qty"))
        .exportable()
}

struct App(Router);

impl App {
    async fn raw(&self, method: &str, url: &str, body: Option<Value>) -> (StatusCode, String) {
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
        (status, String::from_utf8_lossy(&bytes).into_owned())
    }

    async fn send(&self, method: &str, url: &str, body: Option<Value>) -> (StatusCode, Value) {
        let (status, text) = self.raw(method, url, body).await;
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    async fn get(&self, url: &str) -> Value {
        let (status, body) = self.send("GET", url, None).await;
        assert_eq!(status, StatusCode::OK, "{url}: {body}");
        body
    }

    async fn make(&self, url: &str, body: Value) -> Value {
        let (status, row) = self.send("POST", url, Some(body)).await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
        row
    }

    /// The fields a refused create or edit complains about.
    async fn refused(&self, method: &str, url: &str, body: Value) -> Vec<String> {
        let (status, errors) = self.send(method, url, Some(body)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{url}: {errors}");
        let mut fields: Vec<String> = errors["errors"]
            .as_object()
            .map(|errors| errors.keys().cloned().collect())
            .unwrap_or_default();
        fields.sort();
        fields
    }

    async fn item(&self, order: i64, line: i32, note: &str) -> Value {
        let body = json!({ "order_id": order, "line_no": line, "note": note });
        self.make(ITEMS, body).await
    }
}

fn mounted(ctx: &AppContext, active_admin: ActiveAdmin) -> App {
    let router = active_admin
        .authorize(|_, _| async { true })
        .mount(Router::new(), ctx)
        .unwrap();
    App(router)
}

async fn app_with(items: Resource) -> (App, AppContext) {
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(items)
        .resource(orders_resource())
        .resource(stock_resource());
    (mounted(&ctx, active_admin), ctx)
}

async fn app() -> App {
    app_with(items_resource()).await.0
}

fn encoded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'~' | b'.' | b'_') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}

/// The address of a record, as the panel writes it.
fn at(resource: &str, id: &str) -> String {
    let id = if id.starts_with('~') || id == "date_hierarchy" {
        format!("~{id}")
    } else {
        id.to_string()
    };
    format!("{resource}/{}", encoded(&id))
}

fn ids(list: &Value) -> Vec<String> {
    let rows = list["rows"].as_array().expect("rows");
    rows.iter()
        .map(|row| row["id"].as_str().expect("an id").to_string())
        .collect()
}

#[tokio::test]
async fn a_record_is_named_by_all_its_key() {
    let app = app().await;
    assert_eq!(app.item(1, 2, "a").await["id"], "1_2");
    app.item(1, 1, "b").await;
    app.item(2, 2, "c").await;

    let row = app.get(&at(ITEMS, "1_2")).await;
    assert_eq!((&row["id"], &row["note"]), (&json!("1_2"), &json!("a")));
    let url = at(ITEMS, "1_2");
    // Sending the key back as it is does no harm.
    let (status, row) = app
        .send(
            "PATCH",
            &url,
            Some(json!({ "order_id": 1, "line_no": 2, "note": "changed" })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["id"], "1_2");
    for (field, value) in [("order_id", 2), ("line_no", 3)] {
        assert_eq!(
            app.refused("PATCH", &url, json!({ field: value })).await,
            [field]
        );
    }
    assert_eq!(app.get(&url).await["note"], "changed");

    let (status, body) = app.send("DELETE", &url, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let mut left = ids(&app.get(ITEMS).await);
    left.sort();
    assert_eq!(left, ["1_1", "2_2"]);
}

#[tokio::test]
async fn an_id_written_any_other_way_is_not_found() {
    let app = app().await;
    app.item(1, 2, "a").await;
    for id in [
        "1", "1_2_3", "01_2", "1_02", "1_+2", "1_x", "1_2_", "_2", "1~1_2", "a",
    ] {
        for method in ["GET", "PATCH", "DELETE"] {
            let body = (method == "PATCH").then(|| json!({ "note": "no" }));
            let (status, body) = app.send(method, &at(ITEMS, id), body).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{method} {id}: {body}");
        }
    }
    let (status, _) = app
        .send(
            "POST",
            &format!("{ITEMS}/bulk-delete"),
            Some(json!({ "ids": ["01_2"] })),
        )
        .await;
    assert!(status.is_client_error(), "{status}");
    assert_eq!(app.get(&at(ITEMS, "1_2")).await["note"], "a");
}

#[tokio::test]
async fn a_key_is_filled_in_and_unused() {
    let app = app().await;
    app.item(1, 1, "a").await;
    let missing = app
        .refused("POST", ITEMS, json!({ "order_id": 1, "note": "no line" }))
        .await;
    assert_eq!(missing, ["line_no"]);
    let taken = app
        .refused(
            "POST",
            ITEMS,
            json!({ "order_id": 1, "line_no": 1, "note": "again" }),
        )
        .await;
    assert_eq!(taken, ["line_no", "order_id"]);
}

/// A record another request made between the check and the insert.
#[tokio::test]
async fn a_key_taken_in_a_race_is_refused_the_same_way() {
    let (app, ctx) = app_with(items_resource()).await;
    ctx.db
        .execute_unprepared(
            "CREATE TRIGGER race BEFORE INSERT ON order_items WHEN NEW.note = 'race' BEGIN \
             INSERT INTO order_items VALUES (NEW.order_id, NEW.line_no, 'first', NULL, 0); END",
        )
        .await
        .unwrap();
    let taken = app
        .refused(
            "POST",
            ITEMS,
            json!({ "order_id": 1, "line_no": 1, "note": "race" }),
        )
        .await;
    assert_eq!(taken, ["line_no", "order_id"]);
}

#[tokio::test]
async fn the_app_may_fill_a_part_in_but_not_change_it() {
    let items = keyed_items()
        .field(Field::belongs_to("order_id", "orders", "name"))
        .field(Field::text("note"))
        .before_save(|mut saving| async move {
            if saving.id().is_none() {
                saving.set("line_no", 7);
            } else if saving.values.get("note") == Some(&json!("move")) {
                saving.set("line_no", 8);
            }
            Ok(saving)
        });
    let (app, _) = app_with(items).await;
    let row = app.make(ITEMS, json!({ "order_id": 1, "note": "a" })).await;
    assert_eq!(row["id"], "1_7");
    let fields = app
        .refused("PATCH", &at(ITEMS, "1_7"), json!({ "note": "move" }))
        .await;
    assert_eq!(fields, ["line_no"]);
    assert_eq!(app.get(&at(ITEMS, "1_7")).await["note"], "a");

    // With nothing to fill it, the refusal names the column.
    let items = keyed_items()
        .field(Field::belongs_to("order_id", "orders", "name"))
        .field(Field::text("note"));
    let (app, _) = app_with(items).await;
    let fields = app
        .refused("POST", ITEMS, json!({ "order_id": 1, "note": "a" }))
        .await;
    assert_eq!(fields, ["line_no"]);
}

#[tokio::test]
async fn lists_sort_and_page_by_the_key_columns() {
    let app = app().await;
    for (order, line) in [(2, 1), (1, 2), (10, 1), (1, 1), (2, 2)] {
        app.item(order, line, "n").await;
    }
    // As numbers: 10 comes after 2.
    let up = ["1_1", "1_2", "2_1", "2_2", "10_1"];
    let down: Vec<&str> = up.iter().rev().copied().collect();
    assert_eq!(ids(&app.get(ITEMS).await), down);
    // Equal values are told apart by the key.
    assert_eq!(ids(&app.get(&format!("{ITEMS}?sort=note")).await), up);
    let by_line = ids(&app.get(&format!("{ITEMS}?sort=line_no")).await);
    assert_eq!(by_line, ["1_1", "2_1", "10_1", "1_2", "2_2"]);

    let (app, _) = app_with(items_resource().per_page(2).pagination(Pagination::Cursor)).await;
    for (order, line) in [(2, 1), (1, 2), (10, 1), (1, 1), (2, 2)] {
        app.item(order, line, "n").await;
    }
    let url = format!("{ITEMS}?sort=note");
    let mut page = app.get(&url).await;
    let mut seen = ids(&page);
    while let Some(next) = page["cursors"]["next"].as_str() {
        page = app.get(&format!("{url}&cursor={next}")).await;
        seen.extend(ids(&page));
        assert!(seen.len() <= up.len(), "{seen:?}");
    }
    assert_eq!(seen, up);
    let previous = page["cursors"]["previous"].as_str().expect("a cursor");
    let page = app.get(&format!("{url}&cursor={previous}")).await;
    assert_eq!(ids(&page), ["2_1", "2_2"]);
}

#[tokio::test]
async fn relations_from_the_resource_work() {
    let app = app().await;
    for (order, line) in [(1, 1), (1, 2), (2, 1)] {
        app.item(order, line, "n").await;
    }
    assert_eq!(app.get(&format!("{ITEMS}?f.order_id=1")).await["total"], 2);
    let related = app
        .get(&format!("{ORDERS}/1/has_many/items/order_id"))
        .await;
    assert_eq!(related["total"], 2, "{related}");
    assert_eq!(app.get(&format!("{ORDERS}/1")).await["items_count"], 2);
    // An order still in use stays.
    let (status, _) = app.send("DELETE", &format!("{ORDERS}/1"), None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let found = app.get("/admin/api/search?q=2_1").await;
    assert!(found.to_string().contains("\"2_1\""), "{found}");
}

#[tokio::test]
async fn selections_reach_exactly_the_records_named() {
    let given = Arc::new(Mutex::new(Vec::new()));
    let seen = given.clone();
    let check = CustomAction::new("check", "Check", move |_, ids: Vec<Id>| {
        let seen = seen.clone();
        async move {
            seen.lock()
                .unwrap()
                .extend(ids.iter().filter_map(Id::parts));
            Ok("Checked".to_string())
        }
    });
    let (app, _) = app_with(items_resource().action(check)).await;
    for (order, line) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
        app.item(order, line, "n").await;
    }
    let picked = json!(["1_2", "2_1"]);
    let (status, body) = app
        .send(
            "POST",
            &format!("{ITEMS}/actions/check"),
            Some(json!({ "ids": picked })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mut parts = given.lock().unwrap().clone();
    parts.sort();
    assert_eq!(parts, [["1", "2"], ["2", "1"]]);

    let (status, body) = app
        .send(
            "POST",
            &format!("{ITEMS}/bulk"),
            Some(json!({ "ids": picked, "changes": { "done": true } })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["saved"], 2, "{body}");
    assert_eq!(app.get(&at(ITEMS, "1_2")).await["done"], true);
    assert_eq!(app.get(&at(ITEMS, "1_1")).await["done"], false);

    let (status, csv) = app
        .raw("GET", &format!("{ITEMS}/export?ids=1_2,2_1"), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{csv}");
    assert_eq!(csv.lines().count(), 3, "{csv}");
    assert!(csv.contains("1_2") && !csv.contains("1_1"), "{csv}");

    let (status, body) = app
        .send(
            "POST",
            &format!("{ITEMS}/bulk-delete"),
            Some(json!({ "ids": picked })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["deleted"], 2);
    let mut left = ids(&app.get(ITEMS).await);
    left.sort();
    assert_eq!(left, ["1_1", "2_2"]);
}

#[tokio::test]
async fn strings_and_uuids_make_keys_too() {
    let app = app().await;
    let sku = "a_b~c,d";
    let row = app
        .make(STOCK, json!({ "sku": sku, "batch": BATCH, "qty": 1 }))
        .await;
    let id = format!("a~1b~0c,d_{BATCH}");
    assert_eq!(row["id"], id);
    assert_eq!(Id::from_parts(&[sku, BATCH]).unwrap().to_string(), id);
    assert_eq!(app.get(&at(STOCK, &id)).await["sku"], sku);
    // A sku that starts the id with `~`, and an ordinary one.
    for (sku, batch) in [("_x", BATCH), ("date", BATCH)] {
        let row = app
            .make(STOCK, json!({ "sku": sku, "batch": batch, "qty": 1 }))
            .await;
        let id = row["id"].as_str().unwrap().to_string();
        assert_eq!(app.get(&at(STOCK, &id)).await["sku"], sku);
    }
    for wrong in [
        format!("a_b_{BATCH}"),
        format!("a~1b~0c,d_{}", BATCH.to_uppercase()),
        "a~1b~0c,d_nope".to_string(),
        format!("A~1b~0c,d_{BATCH}"),
    ] {
        let (status, body) = app.send("GET", &at(STOCK, &wrong), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{wrong}: {body}");
    }

    let fields = app
        .refused(
            "POST",
            STOCK,
            json!({ "sku": "n", "batch": "nope", "qty": 1 }),
        )
        .await;
    assert_eq!(fields, ["batch"]);
    let long = "x".repeat(230);
    let fields = app
        .refused(
            "POST",
            STOCK,
            json!({ "sku": long, "batch": BATCH, "qty": 1 }),
        )
        .await;
    assert_eq!(fields, ["batch", "sku"]);

    let picked = encoded(&id.replace(',', "%2C"));
    let (status, csv) = app
        .raw("GET", &format!("{STOCK}/export?ids={picked}"), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{csv}");
    assert_eq!(csv.lines().count(), 2, "{csv}");

    let (status, body) = app.send("DELETE", &at(STOCK, &id), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(app.get(STOCK).await["total"], 2);
}

/// A key written into the database that is too long for an id.
#[tokio::test]
async fn a_record_with_too_long_a_key_is_listed_but_not_opened() {
    let (app, ctx) = app_with(items_resource()).await;
    let sku = "x".repeat(300);
    stock::ActiveModel {
        sku: Set(sku.clone()),
        batch: Set(BATCH.parse().unwrap()),
        qty: Set(1),
    }
    .insert(&ctx.db)
    .await
    .unwrap();
    let list = app.get(STOCK).await;
    assert_eq!(list["rows"][0]["sku"], sku, "{list}");
    let (status, _) = app
        .send("GET", &at(STOCK, &format!("{sku}_{BATCH}")), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// More ids than one chain of `OR`s may hold in SQLite.
#[tokio::test]
async fn a_search_engine_may_name_many_records() {
    let items = keyed_items()
        .field(Field::belongs_to("order_id", "orders", "name"))
        .field(Field::number("line_no"))
        .field(Field::text("note"))
        .search_ids(|_, _| async {
            Ok::<_, String>(
                (1..=1000)
                    .filter_map(|line| Id::from_parts(&["1".to_string(), line.to_string()]))
                    .collect(),
            )
        });
    let (app, _) = app_with(items).await;
    app.item(1, 3, "n").await;
    app.item(1, 5, "n").await;
    app.item(2, 3, "n").await;
    let list = app.get(&format!("{ITEMS}?q=zzz")).await;
    assert_eq!(list["total"], 2, "{list}");
}

#[tokio::test]
async fn history_keeps_the_whole_id() {
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(items_resource())
        .resource(orders_resource())
        .history::<changes::Entity, changes::ActiveModel>();
    let app = mounted(&ctx, active_admin);
    app.item(1, 1, "a").await;
    app.item(1, 2, "b").await;
    let (status, body) = app
        .send("PATCH", &at(ITEMS, "1_1"), Some(json!({ "note": "c" })))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let history = app.get(&format!("{ITEMS}/1_1/history")).await;
    assert_eq!(history.as_array().unwrap().len(), 2, "{history}");
}

#[tokio::test]
async fn rules_apply_as_they_do_elsewhere() {
    let items = items_resource()
        .rows(|_, _| async { Condition::all().add(order_items::Column::OrderId.eq(1)) })
        .authorize_record(|_, _, action, record| async move {
            action != Action::Delete || record["line_no"] != 1
        });
    let (app, ctx) = app_with(items).await;
    app.item(1, 1, "a").await;
    app.item(1, 2, "b").await;
    let (status, body) = app
        .send(
            "POST",
            ITEMS,
            Some(json!({ "order_id": 2, "line_no": 1, "note": "outside" })),
        )
        .await;
    assert!(status.is_client_error(), "{status}: {body}");
    assert_eq!(
        order_items::Entity::find()
            .all(&ctx.db)
            .await
            .unwrap()
            .len(),
        2
    );
    ctx.db
        .execute_unprepared("INSERT INTO order_items VALUES (2, 1, 'hidden', NULL, 0)")
        .await
        .unwrap();
    let (status, _) = app.send("GET", &at(ITEMS, "2_1"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = app.send("DELETE", &at(ITEMS, "1_1"), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = app.send("DELETE", &at(ITEMS, "1_2"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

/// An id of numbers shows them, so sqids don't apply to it.
#[tokio::test]
async fn obfuscation_leaves_a_composite_id_as_it_is() {
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .obfuscate_ids(Sqids::default())
        .resource(keyed_items().field(Field::number("order_id")))
        .resource(stock_resource());
    let app = mounted(&ctx, active_admin);
    ctx.db
        .execute_unprepared("INSERT INTO order_items VALUES (1, 1, 'a', NULL, 0)")
        .await
        .unwrap();
    assert_eq!(app.get(&at(ITEMS, "1_1")).await["id"], "1_1");
}

fn refusal(active_admin: ActiveAdmin, ctx: &AppContext) -> String {
    active_admin
        .authorize(|_, _| async { true })
        .mount(Router::new(), ctx)
        .expect_err("mounted")
        .to_string()
}

#[tokio::test]
async fn a_key_that_cannot_work_is_refused_at_boot() {
    let ctx = context().await;
    let keys: Vec<(Resource, &str)> = vec![
        (plain_items().primary_key("order_id"), "two or more"),
        (
            plain_items().primary_key(("order_id", "nope")),
            "no column `nope`",
        ),
        (plain_items().primary_key(("order_id", "order_id")), "twice"),
        (plain_items().primary_key(("order_id", "memo")), "nullable"),
        (
            plain_items().primary_key(("order_id", "done")),
            "must be an integer",
        ),
        (
            plain_items().primary_key(("order_id", "note")),
            "entity's primary key",
        ),
        (
            plain_items().primary_key(["order_id", "line_no", "note"]),
            "entity's primary key",
        ),
        (
            Resource::new::<orders::Entity, orders::ActiveModel>("items", "Items")
                .primary_key(("id", "name")),
            "has an `id` column",
        ),
        (plain_items(), "`primary_key`"),
        (keyed_items().field(Field::text("id")), "declare no field"),
        (keyed_items().mask_columns(&["line_no"]), "`mask_columns`"),
        (keyed_items().has_many("orders", "id"), "`has_many`"),
        (keyed_items().has_one("orders", "id"), "`has_one`"),
        (
            keyed_items().field(Field::count("n", "orders", "id")),
            "count or sum",
        ),
        (
            keyed_items().field(Field::many_to_many::<
                order_items::Entity,
                order_items::ActiveModel,
            >(
                "others", "orders", "name", ("order_id", "line_no")
            )),
            "`many_to_many`",
        ),
        (
            keyed_items()
                .field(Field::number("line_no"))
                .reorderable("line_no"),
            "part of the key",
        ),
        (
            keyed_items().field(Field::number("line_no").inline_editable()),
            "inline_editable",
        ),
        (
            keyed_items()
                .field(Field::number("line_no"))
                .bulk_editable(&["line_no"]),
            "edited in bulk",
        ),
        (
            Resource::array(
                "items",
                "Items",
                vec![SourceColumn {
                    name: "id".into(),
                    kind: ColumnType::Integer,
                    nullable: false,
                }],
                Vec::new(),
            )
            .primary_key(("a", "b")),
            "custom sources",
        ),
    ];
    for (items, says) in keys {
        let active_admin = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(items)
            .resource(Resource::new::<orders::Entity, orders::ActiveModel>(
                "orders", "Orders",
            ));
        let error = refusal(active_admin, &ctx);
        assert!(error.contains(says), "{says}: {error}");
    }
}

#[tokio::test]
async fn nothing_points_at_a_composite_key_with_one_column() {
    let ctx = context().await;
    let pointing = Resource::new::<orders::Entity, orders::ActiveModel>("orders", "Orders")
        .field(Field::belongs_to("id", "items", "note"));
    let error = refusal(
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(items_resource())
            .resource(pointing),
        &ctx,
    );
    assert!(error.contains("points at `items`"), "{error}");

    let nested = Resource::new::<orders::Entity, orders::ActiveModel>("orders", "Orders")
        .field(Field::text("name"))
        .has_many("items", "order_id")
        .nested(Nested::on_form());
    let error = refusal(
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(items_resource())
            .resource(nested),
        &ctx,
    );
    assert!(error.contains("`nested`"), "{error}");
}
