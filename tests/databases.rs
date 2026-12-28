//! The panel's queries on a real database: SQLite in memory unless
//! `ACTIVEADMIN_TEST_DATABASE` holds the URL of a PostgreSQL, MySQL or MariaDB
//! server whose user may create databases. Each test makes one of its own, and
//! drops it at the end.

use activeadmin::Mount;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use activeadmin::{
    ActiveAdmin, Context, Environment, Field, Identity, Pagination, Resource, Storage,
    StorageDriver, StorageError, StorageKind, StoredFile, Summary,
};
use async_trait::async_trait;
use axum::{
    body::{to_bytes, Body},
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use bytes::Bytes;
use hmac::{Hmac, KeyInit, Mac};
use sea_orm::{
    sea_query::Index, ConnectOptions, ConnectionTrait, Database, DatabaseConnection, EntityTrait,
    Schema,
};
use serde_json::{json, Value};
use tower::ServiceExt;

mod shelves {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "shelves")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod goods {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "goods")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub price: i64,
        pub weight: Option<f64>,
        pub code: Option<Uuid>,
        pub day: Option<Date>,
        pub at: Option<DateTimeUtc>,
        pub labels: Option<Json>,
        pub files: Option<Json>,
        pub shelf_id: Option<i64>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// The other shelves a good is on.
mod goods_shelves {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "goods_shelves")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub good_id: i64,
        #[sea_orm(primary_key, auto_increment = false)]
        pub shelf_id: i64,
    }

    /// Only an audited shelf, one whose id an audit has too, can be linked:
    /// a refusal that only the database knows of.
    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {
        #[sea_orm(
            belongs_to = "super::audits::Entity",
            from = "Column::ShelfId",
            to = "super::audits::Column::Id"
        )]
        Audit,
    }

    impl ActiveModelBehavior for ActiveModel {}
}

mod admin_changes {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "admin_changes")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub subject_table: String,
        pub subject_id: i64,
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

mod admin_mfa {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "admin_mfa")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        #[sea_orm(unique)]
        pub pid: String,
        pub secret: String,
        pub enabled: bool,
        pub recovery_codes: Json,
        pub last_step: Option<i64>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// Points at a shelf, and the panel isn't told of it.
mod audits {
    use sea_orm::entity::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "audits")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub shelf_id: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {
        #[sea_orm(
            belongs_to = "super::shelves::Entity",
            from = "Column::ShelfId",
            to = "super::shelves::Column::Id"
        )]
        Shelf,
    }

    impl ActiveModelBehavior for ActiveModel {}
}

mod admin_locks {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "admin_locks")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub resource: String,
        pub record_id: String,
        pub owner_pid: String,
        pub expires_at: DateTimeUtc,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

#[derive(Clone, Default)]
struct Files(Arc<Mutex<BTreeMap<String, Vec<u8>>>>);

#[async_trait]
impl StorageDriver for Files {
    fn kind(&self) -> StorageKind {
        StorageKind::Local
    }

    async fn upload(&self, path: &Path, content: &Bytes) -> Result<(), StorageError> {
        let name = path.to_string_lossy().into_owned();
        self.0.lock().unwrap().insert(name, content.to_vec());
        Ok(())
    }

    async fn download(&self, path: &Path) -> Result<Vec<u8>, StorageError> {
        let files = self.0.lock().unwrap();
        let found = files.get(path.to_string_lossy().as_ref()).cloned();
        found.ok_or_else(|| StorageError::new("no such file"))
    }

    async fn delete(&self, path: &Path) -> Result<(), StorageError> {
        let mut files = self.0.lock().unwrap();
        files.remove(path.to_string_lossy().as_ref());
        Ok(())
    }

    async fn list(&self, _: &Path, _: bool) -> Result<Vec<StoredFile>, StorageError> {
        Ok(Vec::new())
    }
}

/// A database of the test's own.
struct Own {
    db: DatabaseConnection,
    /// The server's connection, and the name to drop.
    made: Option<(DatabaseConnection, String)>,
}

async fn own() -> Own {
    let Ok(server) = std::env::var("ACTIVEADMIN_TEST_DATABASE") else {
        let mut options = ConnectOptions::new("sqlite::memory:");
        options.max_connections(1);
        let db = Database::connect(options).await.unwrap();
        return Own { db, made: None };
    };
    let name = format!("aa_{}", uuid::Uuid::new_v4().simple());
    let admin = Database::connect(&server).await.unwrap();
    let create = format!("CREATE DATABASE {name}");
    admin.execute_unprepared(&create).await.unwrap();
    let (host, _) = server.rsplit_once('/').expect("a URL with a database");
    let db = Database::connect(format!("{host}/{name}")).await.unwrap();
    Own {
        db,
        made: Some((admin, name)),
    }
}

struct Host {
    router: Router,
    files: Files,
    own: Own,
}

async fn host() -> Host {
    let own = own().await;
    let schema = Schema::new(own.db.get_database_backend());
    for table in [
        schema.create_table_from_entity(shelves::Entity),
        schema.create_table_from_entity(goods::Entity),
        schema.create_table_from_entity(audits::Entity),
        schema.create_table_from_entity(goods_shelves::Entity),
        schema.create_table_from_entity(admin_locks::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
        schema.create_table_from_entity(admin_mfa::Entity),
    ] {
        own.db.execute(&table).await.unwrap();
    }
    // As the generated migration has it.
    let one_lock = Index::create()
        .name("one_lock_a_record")
        .table(admin_locks::Entity)
        .col(admin_locks::Column::Resource)
        .col(admin_locks::Column::RecordId)
        .unique()
        .to_owned();
    own.db.execute(&one_lock).await.unwrap();
    let goods = Resource::new::<goods::Entity, goods::ActiveModel>("goods", "Goods")
        .field(Field::text("name").searchable().sortable().filterable())
        .field(
            Field::number("price")
                .searchable()
                .sortable()
                .filterable()
                .summary(Summary::Sum)
                .summary(Summary::Avg)
                .summary(Summary::Count)
                .summary(Summary::Min)
                .summary(Summary::Max),
        )
        .field(Field::number("weight").sortable().summary(Summary::Sum))
        .field(Field::text("code").searchable())
        .field(Field::date("day").sortable().filterable())
        .field(Field::datetime("at").editable().sortable().filterable())
        .field(Field::tags("labels"))
        .field(Field::files("files"))
        .field(Field::belongs_to("shelf_id", "shelves", "name").filterable())
        .field(Field::many_to_many::<
            goods_shelves::Entity,
            goods_shelves::ActiveModel,
        >(
            "also_on", "shelves", "name", ("good_id", "shelf_id")
        ))
        .per_page(3)
        .lockable(Duration::from_secs(300));
    let paged = Resource::new::<goods::Entity, goods::ActiveModel>("paged", "Paged")
        .field(Field::text("name").sortable())
        .field(Field::number("weight").sortable())
        .field(Field::datetime("at").sortable())
        .per_page(3)
        .pagination(Pagination::Cursor);
    let shelves = Resource::new::<shelves::Entity, shelves::ActiveModel>("shelves", "Shelves")
        .field(Field::text("name").searchable());
    let files = Files::default();
    let context = Context::new(
        own.db.clone(),
        Storage::new(files.clone()),
        Environment::Test,
        (),
    );
    let router = ActiveAdmin::new("Databases")
        .open_by_default()
        .signing_key("a key for the tests, long enough to sign with")
        .resource(goods)
        .resource(shelves)
        .resource(paged)
        .locks::<admin_locks::Entity, admin_locks::ActiveModel>()
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>()
        .authenticate(|_: Context, headers: HeaderMap| async move {
            let user = headers.get("x-user")?.to_str().ok()?;
            Some(Identity::session(user, "one session"))
        })
        .auth_paths("/sign-in", "/sign-out")
        .authorize(|_, _| async { true })
        .mount_with(Router::new(), context)
        .unwrap();
    Host { router, files, own }
}

const API: &str = "/admin/api/resources";

impl Host {
    async fn call(
        &self,
        user: &str,
        method: &str,
        url: &str,
        kind: &str,
        body: Vec<u8>,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(if url.starts_with('/') {
                url.to_string()
            } else {
                format!("{API}/{url}")
            })
            .header("x-user", user)
            .header("x-activeadmin-request", "1")
            .header(header::CONTENT_TYPE, kind)
            .header(header::CONTENT_LENGTH, body.len())
            .body(Body::from(body))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn send(&self, method: &str, url: &str, body: Value) -> (StatusCode, Value) {
        let body = body.to_string().into_bytes();
        self.call("ann", method, url, "application/json", body)
            .await
    }

    async fn get(&self, url: &str) -> Value {
        let (status, body) = self.call("ann", "GET", url, "text/plain", Vec::new()).await;
        assert_eq!(status, StatusCode::OK, "{url}: {body}");
        body
    }

    async fn create(&self, resource: &str, body: Value) -> Value {
        let (status, row) = self.send("POST", resource, body).await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
        row
    }

    async fn upload(&self, name: &str) -> String {
        let url = format!("goods/uploads/files?filename={name}");
        let kind = "application/octet-stream";
        let (status, file) = self
            .call("ann", "POST", &url, kind, b"content".to_vec())
            .await;
        assert_eq!(status, StatusCode::CREATED, "{file}");
        file["path"].as_str().unwrap().to_string()
    }

    async fn names(&self, query: &str) -> Vec<String> {
        let list = self.get(&format!("goods?{query}")).await;
        let rows = list["rows"].as_array().unwrap();
        rows.iter()
            .map(|row| row["name"].as_str().unwrap().to_string())
            .collect()
    }

    async fn end(self) {
        let Own { db, made } = self.own;
        drop(self.router);
        db.close().await.unwrap();
        if let Some((admin, name)) = made {
            let drop = format!("DROP DATABASE {name}");
            admin.execute_unprepared(&drop).await.unwrap();
        }
    }
}

fn good(name: &str, price: i64) -> Value {
    json!({ "name": name, "price": price })
}

#[tokio::test]
async fn a_record_keeps_every_kind_of_value() {
    let host = host().await;
    let shelf = host.create("shelves", json!({ "name": "Top" })).await;
    let values = json!({
        "name": "Đèn bàn",
        "price": 9_007_199_254_740_993_i64,
        "weight": 1.5,
        "code": "7f3c1f0e-3f43-4c5e-9d3c-0c9c5b1f2a11",
        "day": "2026-02-28",
        "at": "2026-02-28T10:30:00Z",
        "labels": ["a", "b"],
        "shelf_id": shelf["id"],
    });
    let row = host.create("goods", values.clone()).await;
    let url = format!("goods/{}", row["id"]);
    let read = host.get(&url).await;
    for key in ["name", "weight", "code", "day", "labels", "shelf_id"] {
        assert_eq!(read[key], values[key], "{key}: {read}");
    }
    assert_eq!(read["price"], "9007199254740993");
    let at = read["at"].as_str().unwrap();
    assert!(at.starts_with("2026-02-28T10:30:00"), "{at}");
    assert_eq!(read["_labels"]["shelf_id"], "Top");

    let (status, changed) = host
        .send("PATCH", &url, json!({ "labels": ["c"], "weight": null }))
        .await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    let read = host.get(&url).await;
    assert_eq!(read["labels"], json!(["c"]));
    assert_eq!(read["weight"], Value::Null);

    let (status, _) = host.send("DELETE", &url, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(host.get("goods").await["total"], 0);
    host.end().await;
}

#[tokio::test]
async fn searching_minds_neither_case_nor_wildcards() {
    let host = host().await;
    for (name, price) in [("Desk lamp", 120), ("50% off", 7), ("a_b", 8), ("axb", 9)] {
        host.create("goods", good(name, price)).await;
    }
    assert_eq!(host.names("q=DESK").await, ["Desk lamp"]);
    assert_eq!(host.names("q=50%25").await, ["50% off"]);
    assert_eq!(host.names("q=a_b").await, ["a_b"]);
    // A number is searched as it's written.
    assert_eq!(host.names("q=120").await, ["Desk lamp"]);
    host.end().await;
}

#[tokio::test]
async fn a_uuid_is_searched_as_it_is_shown() {
    let host = host().await;
    let mut body = good("Coded", 1);
    body["code"] = "7f3c1f0e-3f43-4c5e-9d3c-0c9c5b1f2a11".into();
    host.create("goods", body).await;
    host.create("goods", good("Plain", 1)).await;
    assert_eq!(host.names("q=7f3c1f0e-3f43").await, ["Coded"]);
    host.end().await;
}

#[tokio::test]
async fn filters_sorting_and_pages_agree() {
    let host = host().await;
    for n in 1..=7_i64 {
        let mut body = good(&format!("G{n}"), n * 10);
        body["day"] = format!("2026-01-0{n}").into();
        body["at"] = format!("2026-01-0{n}T12:00:00Z").into();
        if n % 2 == 0 {
            body["weight"] = json!(n as f64 / 2.0);
        }
        host.create("goods", body).await;
    }
    assert_eq!(
        host.names("f.price.from=30&f.price.to=50&sort=price").await,
        ["G3", "G4", "G5"]
    );
    assert_eq!(
        host.names("f.day.from=2026-01-06&sort=-day").await,
        ["G7", "G6"]
    );
    assert_eq!(host.names("f.at.to=2026-01-02&sort=at").await, ["G1", "G2"]);
    // Sorted by a column with blanks, every row is on one page, once.
    for sort in ["weight", "-weight"] {
        let mut seen = Vec::new();
        for page in 1..=3 {
            seen.extend(host.names(&format!("sort={sort}&page={page}")).await);
        }
        seen.sort();
        assert_eq!(seen, ["G1", "G2", "G3", "G4", "G5", "G6", "G7"], "{sort}");
    }
    host.end().await;
}

#[tokio::test]
async fn cursors_reach_every_row_once() {
    let host = host().await;
    for n in 1..=8_i64 {
        let mut body = good(["b", "B", "é", "e"][n as usize % 4], n);
        if n % 3 != 0 {
            body["weight"] = json!((n % 4) as f64 / 2.0);
            body["at"] = format!("2026-01-0{}T12:00:00Z", 1 + n % 4).into();
        }
        host.create("goods", body).await;
    }
    for sort in ["name", "-name", "weight", "-weight", "at", "-at"] {
        let mut seen = Vec::new();
        let mut cursor = String::new();
        for _ in 0..8 {
            let list = host.get(&format!("paged?sort={sort}{cursor}")).await;
            let rows = list["rows"].as_array().unwrap();
            seen.extend(rows.iter().map(|row| row["id"].as_i64().unwrap()));
            let Some(next) = list["cursors"]["next"].as_str() else {
                break;
            };
            cursor = format!("&cursor={next}");
        }
        seen.sort_unstable();
        assert_eq!(seen, [1, 2, 3, 4, 5, 6, 7, 8], "{sort}");
    }
    host.end().await;
}

#[tokio::test]
async fn summaries_add_up() {
    let host = host().await;
    for (name, price) in [("A", 1), ("B", 2), ("C", 6)] {
        host.create("goods", good(name, price)).await;
    }
    let list = host.get("goods?summaries=1").await;
    let price = &list["summaries"]["price"];
    for (measure, expected) in [
        ("sum", 9.0),
        ("avg", 3.0),
        ("count", 3.0),
        ("min", 1.0),
        ("max", 6.0),
    ] {
        assert_eq!(price[measure]["all"].as_f64(), Some(expected), "{list}");
    }
    host.end().await;
}

#[tokio::test]
async fn a_file_goes_once_no_record_holds_it() {
    let host = host().await;
    let (one, two) = (host.upload("one.txt").await, host.upload("two.txt").await);
    let mut body = good("First", 1);
    body["files"] = json!([one, two]);
    let first = host.create("goods", body.clone()).await;
    body["files"] = json!([one]);
    host.create("goods", body).await;

    let url = format!("goods/{}", first["id"]);
    let (status, row) = host.send("PATCH", &url, json!({ "files": [] })).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    let left: Vec<String> = host.files.0.lock().unwrap().keys().cloned().collect();
    assert_eq!(left, [one], "the one the other record holds stays");
    host.end().await;
}

#[tokio::test]
async fn a_delete_the_database_refuses_is_explained() {
    let host = host().await;
    let shelf = host.create("shelves", json!({ "name": "Top" })).await;
    let id = shelf["id"].as_i64().unwrap();
    let audit = audits::ActiveModel {
        shelf_id: sea_orm::Set(id),
        ..Default::default()
    };
    audits::Entity::insert(audit)
        .exec(&host.own.db)
        .await
        .unwrap();
    let url = format!("shelves/{id}");
    let (status, body) = host.send("DELETE", &url, Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(host.get(&url).await["name"], "Top");
    host.end().await;
}

#[tokio::test]
async fn only_one_of_two_people_gets_the_lock() {
    let host = host().await;
    let row = host.create("goods", good("Lamp", 1)).await;
    let url = format!("goods/{}/lock", row["id"]);
    let json = "application/json";
    let (ann, _) = host.call("ann", "POST", &url, json, Vec::new()).await;
    assert!(ann.is_success(), "{ann}");
    let (_, bob) = host.call("bob", "POST", &url, json, Vec::new()).await;
    let held = admin_locks::Entity::find().all(&host.own.db).await.unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].owner_pid, "ann", "{bob}");
    // Taking it again moves the time it ends.
    let (again, body) = host.call("ann", "POST", &url, json, Vec::new()).await;
    assert!(again.is_success(), "{body}");
    host.end().await;
}

#[tokio::test]
async fn two_people_at_once_make_one_lock() {
    let host = host().await;
    for n in 1..=5_i64 {
        let row = host.create("goods", good("Lamp", n)).await;
        let url = format!("goods/{}/lock", row["id"]);
        let take = |user| host.call(user, "POST", &url, "application/json", Vec::new());
        let (ann, bob) = tokio::join!(take("ann"), take("bob"));
        for (status, body) in [&ann, &bob] {
            assert!(!status.is_server_error(), "{status} {body}");
        }
        let held = admin_locks::Entity::find().all(&host.own.db).await.unwrap();
        assert_eq!(held.len() as i64, n, "{ann:?} {bob:?}");
    }
    host.end().await;
}

#[tokio::test]
async fn a_change_is_undone_unless_another_came_after_it() {
    let host = host().await;
    let mut body = good("Lamp", 1);
    body["labels"] = json!(["a", "b"]);
    body["weight"] = json!(0.1);
    body["at"] = "2026-02-28T10:30:00Z".into();
    let row = host.create("goods", body).await;
    let url = format!("goods/{}", row["id"]);
    let change = json!({ "labels": ["c"], "weight": 2.7, "at": "2026-03-01T08:00:00Z" });
    let (status, body) = host.send("PATCH", &url, change).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let latest = || async {
        let entries = host.get(&format!("{url}/history")).await;
        assert_eq!(entries[0]["revertible"], true, "{entries}");
        format!("{url}/history/{}/revert", entries[0]["id"])
    };
    let undo = latest().await;
    let (status, body) = host.send("POST", &undo, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let read = host.get(&url).await;
    assert_eq!(read["labels"], json!(["a", "b"]));
    assert_eq!(read["weight"], 0.1);

    host.send("PATCH", &url, json!({ "labels": ["d"] })).await;
    let undo = latest().await;
    host.send("PATCH", &url, json!({ "labels": ["e"] })).await;
    let (status, _) = host.send("POST", &undo, json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(host.get(&url).await["labels"], json!(["e"]));
    host.end().await;
}

#[tokio::test]
async fn links_are_saved_with_the_record_or_not_at_all() {
    let host = host().await;
    let one = host.create("shelves", json!({ "name": "One" })).await;
    let two = host.create("shelves", json!({ "name": "Two" })).await;
    let audit = audits::ActiveModel {
        id: sea_orm::Set(one["id"].as_i64().unwrap()),
        shelf_id: sea_orm::Set(one["id"].as_i64().unwrap()),
    };
    audits::Entity::insert(audit)
        .exec(&host.own.db)
        .await
        .unwrap();
    let mut body = good("Lamp", 1);
    body["also_on"] = json!([one["id"]]);
    let row = host.create("goods", body).await;
    let url = format!("goods/{}", row["id"]);
    assert_eq!(host.get(&url).await["also_on"], json!([one["id"]]));

    // The database refuses the second shelf, after the name was written.
    let change = json!({ "name": "Changed", "also_on": [one["id"], two["id"]] });
    let (status, body) = host.send("PATCH", &url, change).await;
    assert!(!status.is_success(), "{status} {body}");
    let read = host.get(&url).await;
    assert_eq!(read["name"], "Lamp");
    assert_eq!(read["also_on"], json!([one["id"]]));

    let (status, body) = host.send("PATCH", &url, json!({ "also_on": [] })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(host.get(&url).await["also_on"], json!([]));
    host.end().await;
}

/// What an authenticator app shows now.
fn code(secret: &str) -> String {
    let (mut buffer, mut bits, mut key) = (0u32, 0, Vec::new());
    for c in secret.bytes() {
        let value = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"
            .iter()
            .position(|a| *a == c);
        buffer = (buffer << 5) | value.unwrap() as u32;
        bits += 5;
        if bits >= 8 {
            key.push((buffer >> (bits - 8)) as u8);
            bits -= 8;
        }
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let mut mac = Hmac::<sha1::Sha1>::new_from_slice(&key).unwrap();
    mac.update(&(now.unwrap().as_secs() / 30).to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let at = (hash[19] & 15) as usize;
    let number = u32::from_be_bytes([hash[at] & 127, hash[at + 1], hash[at + 2], hash[at + 3]]);
    format!("{:06}", number % 1_000_000)
}

#[tokio::test]
async fn a_recovery_code_sent_twice_at_once_is_used_once() {
    let host = host().await;
    let mfa = |step: &str| format!("/admin/api/mfa/{step}");
    let (status, setup) = host.send("POST", &mfa("setup"), json!({})).await;
    assert_eq!(status, StatusCode::OK, "{setup}");
    let right = json!({ "code": code(setup["secret"].as_str().unwrap()) });
    let (status, done) = host.send("POST", &mfa("enable"), right).await;
    assert_eq!(status, StatusCode::OK, "{done}");

    let recovery = json!({ "code": done["recovery_codes"][0] });
    let path = mfa("verify");
    let verify = || host.send("POST", &path, recovery.clone());
    let (one, two) = tokio::join!(verify(), verify());
    let taken = [&one, &two]
        .iter()
        .filter(|answer| answer.0 == StatusCode::OK)
        .count();
    assert_eq!(taken, 1, "{one:?} {two:?}");
    host.end().await;
}
