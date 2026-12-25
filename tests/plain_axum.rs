//! The panel in a host that is not on Loco: its own sign-in, its own storage,
//! a `Context` built by hand and `ActiveAdmin::mount_with`.
//!
//! Nothing here names `loco_rs`, so these tests run with the `loco` feature
//! off (`cargo test --no-default-features`), which the `panel` tests cannot.

use activeadmin::Mount;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use activeadmin::{
    Action, ActiveAdmin, Context, Environment, Field, Resource, StaffRole, Storage, StorageDriver,
    StorageError, StorageKind, StoredFile,
};
use async_trait::async_trait;
use axum::{
    body::{to_bytes, Body},
    http::{header, HeaderMap, Method, Request, StatusCode},
    Router,
};
use bytes::Bytes;
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Schema};
use serde_json::{json, Value};
use tower::ServiceExt;

mod products {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "products")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub price: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod documents {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "documents")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub attachment: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// Each file's content, and when it was stored (seconds since the epoch).
type Stored = BTreeMap<String, (Vec<u8>, i64)>;

/// The host's own file storage, which also lets a test look inside it.
#[derive(Clone)]
struct Files {
    kind: StorageKind,
    files: Arc<Mutex<Stored>>,
}

impl Files {
    fn new(kind: StorageKind) -> Self {
        Self {
            kind,
            files: Arc::default(),
        }
    }

    fn names(&self) -> Vec<String> {
        self.files.lock().unwrap().keys().cloned().collect()
    }
}

#[async_trait]
impl StorageDriver for Files {
    fn kind(&self) -> StorageKind {
        self.kind
    }

    async fn upload(&self, path: &Path, content: &Bytes) -> Result<(), StorageError> {
        // Stored a minute ago, so a sweep with no grace period finds it old.
        let stored = now() - 60;
        self.files.lock().unwrap().insert(
            path.to_string_lossy().into_owned(),
            (content.to_vec(), stored),
        );
        Ok(())
    }

    async fn download(&self, path: &Path) -> Result<Vec<u8>, StorageError> {
        self.files
            .lock()
            .unwrap()
            .get(path.to_string_lossy().as_ref())
            .map(|(content, _)| content.clone())
            .ok_or_else(|| StorageError::new("no such file"))
    }

    async fn delete(&self, path: &Path) -> Result<(), StorageError> {
        self.files
            .lock()
            .unwrap()
            .remove(path.to_string_lossy().as_ref());
        Ok(())
    }

    async fn list(&self, path: &Path, _recursive: bool) -> Result<Vec<StoredFile>, StorageError> {
        let prefix = path.to_string_lossy().into_owned();
        Ok(self
            .files
            .lock()
            .unwrap()
            .iter()
            .filter(|(name, _)| name.starts_with(&prefix))
            .map(|(name, (_, stored))| StoredFile {
                path: name.clone(),
                is_dir: false,
                last_modified: chrono::DateTime::from_timestamp(*stored, 0),
            })
            .collect())
    }
}

fn now() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap()
}

/// Who is signed in, from the `host=` cookie.
async fn session_user(_: Context, headers: HeaderMap) -> Option<String> {
    let cookies = headers.get(header::COOKIE)?.to_str().ok()?;
    cookies
        .split(';')
        .find_map(|cookie| cookie.trim().strip_prefix("host="))
        .filter(|user| matches!(*user, "admin" | "staff"))
        .map(str::to_string)
}

/// The panel. `staff` may read but not write.
fn panel() -> ActiveAdmin {
    let read_only_for_staff =
        |_, pid: String, action: Action| async move { pid == "admin" || action == Action::Read };
    ActiveAdmin::new("Plain axum")
        .open_by_default()
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::text("name").searchable().sortable())
                .field(Field::number("price").sortable())
                .authorize(read_only_for_staff),
        )
        .resource(
            Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Docs")
                .field(Field::text("name"))
                .field(Field::file("attachment"))
                .authorize(read_only_for_staff),
        )
        .authenticate(session_user)
        .auth_paths("/sign-in", "/sign-out")
        .authorize(|_, _| async { true })
        .staff_role(|_, pid| async move { (pid == "admin").then_some(StaffRole::Developer) })
}

async fn database() -> DatabaseConnection {
    let db = Database::connect("sqlite::memory:").await.unwrap();
    let schema = Schema::new(DbBackend::Sqlite);
    db.execute(&schema.create_table_from_entity(products::Entity))
        .await
        .unwrap();
    db.execute(&schema.create_table_from_entity(documents::Entity))
        .await
        .unwrap();
    db
}

struct Host {
    router: Router,
    context: Context,
    files: Files,
}

async fn host_in(environment: Environment, kind: StorageKind) -> Host {
    let files = Files::new(kind);
    let context = Context::new(
        database().await,
        Storage::new(files.clone()),
        environment,
        (),
    );
    let router = panel().mount_with(Router::new(), context.clone()).unwrap();
    Host {
        router,
        context,
        files,
    }
}

async fn host() -> Host {
    host_in(Environment::Test, StorageKind::Local).await
}

impl Host {
    async fn raw(
        &self,
        method: Method,
        uri: &str,
        user: Option<&str>,
        body: Vec<u8>,
        json_body: bool,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut request = Request::builder().method(method).uri(uri);
        if json_body {
            request = request.header(header::CONTENT_TYPE, "application/json");
        }
        if let Some(user) = user {
            request = request.header(header::COOKIE, format!("host={user}"));
        }
        let response = self
            .router
            .clone()
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, headers, bytes.to_vec())
    }

    async fn call(
        &self,
        method: Method,
        uri: &str,
        user: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let payload = body.map(|value| value.to_string().into_bytes());
        let has_body = payload.is_some();
        let (status, _, bytes) = self
            .raw(method, uri, user, payload.unwrap_or_default(), has_body)
            .await;
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// An upload of raw bytes, which is a write and carries the panel's marker.
    async fn upload(&self, user: &str, filename: &str, content: Vec<u8>) -> (StatusCode, Value) {
        let uri = format!("{DOCUMENTS}/uploads/attachment?filename={filename}");
        let response = self
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(uri)
                    .header(header::COOKIE, format!("host={user}"))
                    .header("x-activeadmin-request", "1")
                    .header(header::CONTENT_TYPE, "application/octet-stream")
                    .body(Body::from(content))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// A write, which the panel only accepts marked as its own request.
    async fn write(
        &self,
        method: Method,
        uri: &str,
        user: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, format!("host={user}"))
            .header("x-activeadmin-request", "1");
        if body.is_none() {
            request = request.header(header::CONTENT_LENGTH, "0");
        }
        let body = body.map_or_else(Body::empty, |value| Body::from(value.to_string()));
        let response = self
            .router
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
}

const PRODUCTS: &str = "/admin/api/resources/products";
const DOCUMENTS: &str = "/admin/api/resources/documents";

#[tokio::test]
async fn the_hosts_own_sign_in_decides_who_gets_in() {
    let host = host().await;

    for (user, expected) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some("stranger"), StatusCode::UNAUTHORIZED),
        (Some("staff"), StatusCode::OK),
        (Some("admin"), StatusCode::OK),
    ] {
        let (status, _) = host.call(Method::GET, PRODUCTS, user, None).await;
        assert_eq!(status, expected, "{user:?}");
    }
}

#[tokio::test]
async fn a_record_is_created_listed_changed_and_deleted() {
    let host = host().await;

    let (status, created) = host
        .write(
            Method::POST,
            PRODUCTS,
            "admin",
            Some(json!({"name": "Desk", "price": 480})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let url = format!("{PRODUCTS}/{}", created["id"]);

    let (_, list) = host.call(Method::GET, PRODUCTS, Some("staff"), None).await;
    assert_eq!(list["rows"][0]["name"], "Desk");

    let (status, changed) = host
        .write(
            Method::PUT,
            &url,
            "admin",
            Some(json!({"name": "Oak desk", "price": 500})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_eq!(changed["name"], "Oak desk");

    let (status, _) = host.write(Method::DELETE, &url, "admin", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = host.call(Method::GET, &url, Some("admin"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn staff_may_read_but_the_resource_rule_stops_their_writes() {
    let host = host().await;

    let (status, _) = host
        .write(
            Method::POST,
            PRODUCTS,
            "staff",
            Some(json!({"name": "Desk", "price": 1})),
        )
        .await;

    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, list) = host.call(Method::GET, PRODUCTS, Some("admin"), None).await;
    assert_eq!(list["rows"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn files_go_through_the_storage_the_host_gave() {
    let host = host().await;
    let content = vec![7u8; 3 * 1024 * 1024];

    let (status, uploaded) = host.upload("admin", "report.txt", content.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{uploaded}");
    let path = uploaded["path"].as_str().unwrap().to_string();
    assert!(path.starts_with("station/documents/attachment/"), "{path}");
    assert_eq!(host.files.names(), vec![path.clone()]);

    let (status, row) = host
        .write(
            Method::POST,
            DOCUMENTS,
            "admin",
            Some(json!({"name": "R", "attachment": path})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let file = format!("{DOCUMENTS}/{}/files/attachment", row["id"]);

    let (status, _, downloaded) = host
        .raw(Method::GET, &file, Some("staff"), Vec::new(), false)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(downloaded, content);

    let (status, _) = host
        .write(
            Method::PUT,
            &format!("{DOCUMENTS}/{}", row["id"]),
            "admin",
            Some(json!({"name": "R", "attachment": null})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(host.files.names().is_empty(), "the unused file is deleted");
}

#[tokio::test]
async fn an_upload_no_record_holds_is_swept_through_the_hosts_storage() {
    let host = host().await;
    let (status, uploaded) = host
        .upload("admin", "orphan.txt", b"left behind".to_vec())
        .await;
    assert_eq!(status, StatusCode::CREATED, "{uploaded}");
    assert_eq!(host.files.names().len(), 1);

    // `delete_unused_uploads` takes a `Context` as well as an `AppContext`.
    let deleted = panel()
        .delete_unused_uploads(host.context.clone(), Duration::ZERO)
        .await
        .unwrap();

    assert_eq!(deleted, 1);
    assert!(host.files.names().is_empty());
}

#[tokio::test]
async fn the_status_page_reports_the_environment_and_storage_the_host_gave() {
    for (environment, kind, storage, name) in [
        (
            Environment::Production,
            StorageKind::Local,
            "local",
            "production",
        ),
        (
            Environment::Development,
            StorageKind::External,
            "external",
            "development",
        ),
        (
            Environment::Other("staging".into()),
            StorageKind::Unconfigured,
            "default",
            "staging",
        ),
    ] {
        let host = host_in(environment, kind).await;

        let (status, snapshot) = host
            .call(Method::GET, "/admin/api/status", Some("admin"), None)
            .await;

        assert_eq!(status, StatusCode::OK, "{snapshot}");
        assert_eq!(snapshot["storage"], storage);
        assert_eq!(snapshot["diagnostics"]["environment"], name);
        assert_eq!(snapshot["diagnostics"]["database"], "Sqlite");
    }
}

#[tokio::test]
async fn mount_with_leaves_out_what_only_a_loco_app_has() {
    // No bearer reader is installed, so without `authenticate` nobody gets in.
    let result = ActiveAdmin::new("No sign-in")
        .open_by_default()
        .authorize(|_, _| async { true })
        .mount_with(Router::new(), host().await.context);

    assert!(
        matches!(&result, Err(error) if error.to_string().contains("nothing signs users in")),
        "{result:?}"
    );
}
