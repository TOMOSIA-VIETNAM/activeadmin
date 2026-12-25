use activeadmin::Mount;
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use activeadmin::{
    Action, ActiveAdmin, Context, DirectUploadDriver, Field, Identity, PresignedUpload, Resource,
    Rows, Storage, StorageDriver, StorageError, StorageKind, StoredFile, UploadObject,
};
use async_trait::async_trait;
use axum::{
    body::{to_bytes, Body, Bytes},
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};
use tower::ServiceExt;

use crate::support::{context, documents, DOCUMENTS};

const FIRST: &str = "/admin/api/resources/documents/uploads/attachment/direct";
const DONE: &str = "/admin/api/resources/documents/uploads/attachment/direct/complete";
const BIG: u64 = 112 * 1024 * 1024;

#[derive(Clone)]
struct TestStorage {
    origin: String,
    objects: Arc<Mutex<HashMap<String, (u64, Bytes)>>>,
}

impl TestStorage {
    fn new(origin: &str) -> Self {
        Self {
            origin: origin.into(),
            objects: Arc::default(),
        }
    }

    fn store(&self, path: &str, size: u64, prefix: Bytes) {
        self.objects
            .lock()
            .unwrap()
            .insert(path.into(), (size, prefix));
    }
}

#[async_trait]
impl StorageDriver for TestStorage {
    fn kind(&self) -> StorageKind {
        StorageKind::External
    }

    fn direct_uploads(&self) -> Option<&dyn DirectUploadDriver> {
        Some(self)
    }

    async fn upload(&self, _: &Path, _: &Bytes) -> Result<(), StorageError> {
        panic!("the panel must not receive the direct upload body")
    }

    async fn download(&self, path: &Path) -> Result<Vec<u8>, StorageError> {
        // Only a picture held to a shape is read back.
        assert!(
            path.extension().is_some_and(|extension| extension == "png"),
            "direct upload verification must not download the whole object"
        );
        let objects = self.objects.lock().unwrap();
        let (_, content) = objects
            .get(path.to_str().unwrap())
            .ok_or_else(|| StorageError::new("missing object"))?;
        Ok(content.to_vec())
    }

    async fn delete(&self, path: &Path) -> Result<(), StorageError> {
        self.objects.lock().unwrap().remove(path.to_str().unwrap());
        Ok(())
    }

    async fn list(&self, _: &Path, _: bool) -> Result<Vec<StoredFile>, StorageError> {
        Ok(Vec::new())
    }
}

#[async_trait]
impl DirectUploadDriver for TestStorage {
    async fn presign_upload(
        &self,
        path: &Path,
        _size: u64,
        expires: Duration,
    ) -> Result<PresignedUpload, StorageError> {
        assert_eq!(expires, Duration::from_secs(900));
        Ok(PresignedUpload {
            url: format!("{}/{}", self.origin, path.display()),
            headers: vec![("content-type".into(), "application/octet-stream".into())],
        })
    }

    async fn inspect_upload(
        &self,
        path: &Path,
        prefix_bytes: usize,
    ) -> Result<UploadObject, StorageError> {
        assert!(prefix_bytes <= 16 * 1024);
        let objects = self.objects.lock().unwrap();
        let (size, prefix) = objects
            .get(path.to_str().unwrap())
            .ok_or_else(|| StorageError::new("missing object"))?;
        Ok(UploadObject {
            size: *size,
            prefix: prefix.slice(..prefix_bytes.min(prefix.len())),
        })
    }

    async fn copy_upload(&self, from: &Path, to: &Path) -> Result<(), StorageError> {
        let mut objects = self.objects.lock().unwrap();
        let object = objects
            .get(from.to_str().unwrap())
            .cloned()
            .ok_or_else(|| StorageError::new("missing stage"))?;
        assert!(objects
            .insert(to.to_str().unwrap().into(), object)
            .is_none());
        Ok(())
    }
}

fn resource() -> Resource {
    Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Documents")
        .field(Field::text("name"))
        .field(
            Field::file("attachment")
                .accept(&["application/pdf"])
                .max_size(160 * 1024 * 1024)
                .visible_if(|_, pid| async move { pid != "hidden" })
                .direct_upload(),
        )
        .authorize(|_, pid, action| async move { pid != "reader" || action == Action::Read })
        .rows(|_, pid| async move {
            if pid == "admin" {
                Rows::All
            } else {
                Condition::all()
                    .add(documents::Column::Name.ne("Private"))
                    .into()
            }
        })
}

fn panel() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .authenticate(|_, headers| async move {
            let user = headers
                .get(header::COOKIE)?
                .to_str()
                .ok()?
                .strip_prefix("direct_test=")?;
            Some(Identity::session(user, format!("fixture-{user}")))
        })
        .auth_paths("/login", "/logout")
        .authorize(|_, _| async { true })
        .resource(resource())
        .resource(
            Resource::new::<documents::Entity, documents::ActiveModel>("alias", "Alias")
                .field(Field::text("name"))
                .field(Field::file("attachment")),
        )
        .resource(
            Resource::new::<documents::Entity, documents::ActiveModel>("banners", "Banners")
                .field(Field::text("name"))
                .field(
                    Field::file("attachment")
                        .aspect_ratio("16:9")
                        .direct_upload(),
                ),
        )
}

async fn fixture(storage: TestStorage) -> Context {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(documents::Entity))
        .await
        .unwrap();
    let mut ctx = activeadmin::context_of(&ctx);
    ctx.storage = Storage::new(storage);
    ctx
}

async fn call(
    router: &Router,
    method: &str,
    url: &str,
    user: &str,
    input: Value,
) -> (StatusCode, HeaderMap, Value) {
    let req = Request::builder()
        .method(method)
        .uri(url)
        .header(header::COOKIE, format!("direct_test={user}"))
        .header("x-activeadmin-request", "1")
        .header("x-locale", "vi")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(input.to_string()))
        .unwrap();
    let (parts, body) = router.clone().oneshot(req).await.unwrap().into_parts();
    let body = to_bytes(body, 1024 * 1024).await.unwrap();
    (
        parts.status,
        parts.headers,
        serde_json::from_slice(&body).unwrap_or_default(),
    )
}

fn staging(grant: &Value) -> String {
    format!("station-pending/{}", grant["token"].as_str().unwrap())
}

#[tokio::test]
async fn verifies_large_files_and_binds_the_saved_path_to_its_grant() {
    let storage = TestStorage::new("https://files.example.test");
    let ctx = fixture(storage.clone()).await;
    let router = panel().mount_with(Router::new(), ctx).unwrap();

    let request = json!({"filename":"manual.pdf","size":BIG});
    let (status, headers, grant) = call(&router, "POST", FIRST, "admin", request.clone()).await;
    assert_eq!(status, StatusCode::OK, "{grant}");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(
        grant["url"],
        format!("https://files.example.test/{}", staging(&grant))
    );
    assert_eq!(
        call(&router, "POST", FIRST, "reader", request.clone())
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&router, "POST", FIRST, "hidden", request).await.0,
        StatusCode::NOT_FOUND
    );

    let complete = json!({"token":grant["token"]});
    assert_eq!(
        call(&router, "POST", DONE, "staff", complete.clone())
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    storage.store(&staging(&grant), BIG, Bytes::from_static(b"%PDF-1.7"));
    let (status, _, verified) = call(&router, "POST", DONE, "admin", complete.clone()).await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    let path = verified["path"].as_str().unwrap();
    assert!(path.starts_with("station/documents/attachment/direct-"));
    assert!(!storage
        .objects
        .lock()
        .unwrap()
        .contains_key(&staging(&grant)));
    assert_eq!(
        call(&router, "POST", DONE, "admin", complete).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    storage.store(
        &staging(&grant),
        BIG + 1,
        Bytes::from_static(b"incompatible"),
    );
    assert_eq!(storage.objects.lock().unwrap().get(path).unwrap().0, BIG);

    for (url, user, file) in [
        (DOCUMENTS, "staff", path),
        (
            DOCUMENTS,
            "admin",
            "station/documents/attachment/direct-made-up/manual.pdf",
        ),
        ("/admin/api/resources/alias", "admin", path),
    ] {
        let (status, _, failure) = call(
            &router,
            "POST",
            url,
            user,
            json!({"name":"Wrong","attachment":file}),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{failure}");
        assert!(failure["errors"]["attachment"]
            .as_str()
            .unwrap()
            .contains("xác nhận"));
    }
    let (status, _, saved) = call(
        &router,
        "POST",
        DOCUMENTS,
        "admin",
        json!({"name":"Guide","attachment":path}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{saved}");
    assert_eq!(saved["attachment"], path);
    let record = format!("{DOCUMENTS}/{}", saved["id"]);
    assert_eq!(
        call(
            &router,
            "PATCH",
            &record,
            "staff",
            json!({"name":"Renamed","attachment":path})
        )
        .await
        .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn checks_record_scope_size_and_type_and_rejects_legacy_upload_route() {
    let storage = TestStorage::new("https://files.example.test");
    let ctx = fixture(storage.clone()).await;
    let router = panel().mount_with(Router::new(), ctx).unwrap();
    let (_, _, hidden) = call(
        &router,
        "POST",
        DOCUMENTS,
        "admin",
        json!({"name":"Private"}),
    )
    .await;
    assert_eq!(
        call(
            &router,
            "POST",
            FIRST,
            "staff",
            json!({"filename":"manual.pdf","size":BIG,"record":hidden["id"].to_string()})
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(
            &router,
            "POST",
            FIRST,
            "admin",
            json!({"filename":"large.pdf","size":2*BIG})
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        call(
            &router,
            "POST",
            "/admin/api/resources/documents/uploads/attachment?filename=test.pdf",
            "admin",
            json!("bytes")
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );

    for (size, prefix) in [
        (BIG + 1, Bytes::from_static(b"%PDF-1.7")),
        (BIG, Bytes::from_static(b"<html>")),
    ] {
        let (_, _, grant) = call(
            &router,
            "POST",
            FIRST,
            "admin",
            json!({"filename":"manual.pdf","size":BIG}),
        )
        .await;
        storage.store(&staging(&grant), size, prefix);
        let (status, _, failure) = call(
            &router,
            "POST",
            DONE,
            "admin",
            json!({"token":grant["token"]}),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{failure}");
        assert!(failure["errors"]["attachment"].is_string());
        assert!(storage.objects.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn edit_grants_can_only_be_completed_and_saved_for_the_requested_record() {
    let storage = TestStorage::new("https://files.example.test");
    let router = panel()
        .mount_with(Router::new(), fixture(storage.clone()).await)
        .unwrap();
    let mut records = Vec::new();
    for name in ["First", "Second"] {
        let (status, _, saved) =
            call(&router, "POST", DOCUMENTS, "admin", json!({ "name": name })).await;
        assert_eq!(status, StatusCode::CREATED, "{saved}");
        records.push(saved["id"].to_string());
    }
    let (status, _, grant) = call(
        &router,
        "POST",
        FIRST,
        "admin",
        json!({"filename":"manual.pdf","size":BIG,"record":records[0]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{grant}");
    storage.store(&staging(&grant), BIG, Bytes::from_static(b"%PDF-1.7"));
    let complete = |record: &str| json!({"token":grant["token"],"record":record});
    assert_eq!(
        call(&router, "POST", DONE, "admin", complete(&records[1]))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (status, _, verified) = call(&router, "POST", DONE, "admin", complete(&records[0])).await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    let attach = json!({"attachment":verified["path"]});
    for (id, expected) in [
        (&records[1], StatusCode::UNPROCESSABLE_ENTITY),
        (&records[0], StatusCode::OK),
    ] {
        let (status, _, saved) = call(
            &router,
            "PATCH",
            &format!("{DOCUMENTS}/{id}"),
            "admin",
            attach.clone(),
        )
        .await;
        assert_eq!(status, expected, "{saved}");
    }
}

#[tokio::test]
async fn rejects_unsupported_storage_and_non_file_declarations_at_mount() {
    let ctx = activeadmin::context_of(&context().await);
    let error = panel().mount_with(Router::new(), ctx.clone()).unwrap_err();
    assert!(error.to_string().contains("storage driver"), "{error}");
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(
            Resource::new::<documents::Entity, documents::ActiveModel>("documents", "Documents")
                .field(Field::text("name").direct_upload()),
        )
        .mount_with(Router::new(), ctx)
        .unwrap_err();
    assert!(error.to_string().contains("writable file field"), "{error}");
}

#[tokio::test]
async fn a_direct_upload_of_an_item_is_bound_to_its_own_field() {
    use crate::repeater_fields::albums;

    let storage = TestStorage::new("https://files.example.test");
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(albums::Entity))
        .await
        .unwrap();
    let mut ctx = activeadmin::context_of(&ctx);
    ctx.storage = Storage::new(storage.clone());
    let item = || {
        Field::file("scan")
            .accept(&["application/pdf"])
            .direct_upload()
    };
    let resource = Resource::new::<albums::Entity, albums::ActiveModel>("albums", "Albums")
        .field(Field::text("name"))
        .field(Field::repeater(
            "shots",
            [item(), Field::repeater("more", [item()])],
        ));
    let router = panel()
        .resource(resource)
        .mount_with(Router::new(), ctx)
        .unwrap();
    let albums = "/admin/api/resources/albums";
    let begin = format!("{albums}/uploads/shots.more.scan/direct");
    let request = json!({ "filename": "a.pdf", "size": 8 });
    let (status, _, grant) = call(&router, "POST", &begin, "admin", request).await;
    assert_eq!(status, StatusCode::OK, "{grant}");
    storage.store(&staging(&grant), 8, Bytes::from_static(b"%PDF-1.7"));
    let done = format!("{begin}/complete");
    let complete = json!({ "token": grant["token"] });
    let (status, _, verified) = call(&router, "POST", &done, "admin", complete).await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    let path = verified["path"].as_str().unwrap();
    assert!(path.starts_with("station/albums/shots.more.scan/direct-"));

    // Not for the field beside it, nor for someone else.
    for (user, shots) in [
        ("admin", json!([{ "scan": path }])),
        ("staff", json!([{ "more": [{ "scan": path }] }])),
    ] {
        let body = json!({ "name": "A", "shots": shots });
        let (status, _, failure) = call(&router, "POST", albums, user, body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{failure}");
    }
    let body = json!({ "name": "A", "shots": [{ "more": [{ "scan": path }] }] });
    let (status, _, saved) = call(&router, "POST", albums, "admin", body).await;
    assert_eq!(status, StatusCode::CREATED, "{saved}");
}

#[tokio::test]
async fn a_direct_upload_of_the_wrong_shape_is_refused() {
    let storage = TestStorage::new("https://files.example.test");
    let ctx = fixture(storage.clone()).await;
    let router = panel().mount_with(Router::new(), ctx).unwrap();
    let banners = "/admin/api/resources/banners";
    let first = format!("{banners}/uploads/attachment/direct");
    let done = format!("{first}/complete");

    for (width, height, expected) in [
        (20, 20, StatusCode::UNPROCESSABLE_ENTITY),
        (32, 18, StatusCode::OK),
    ] {
        let mut picture = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(width, height)
            .write_to(&mut picture, image::ImageFormat::Png)
            .unwrap();
        let picture = Bytes::from(picture.into_inner());
        let request = json!({"filename":"a.png","size":picture.len()});
        let (status, _, grant) = call(&router, "POST", &first, "admin", request).await;
        assert_eq!(status, StatusCode::OK, "{grant}");
        storage.store(&staging(&grant), picture.len() as u64, picture);
        let complete = json!({"token":grant["token"]});
        let (status, _, reply) = call(&router, "POST", &done, "admin", complete).await;
        assert_eq!(status, expected, "{reply}");
        if status == StatusCode::OK {
            let record = json!({"name":"Banner","attachment":reply["path"]});
            let (status, _, saved) = call(&router, "POST", banners, "admin", record).await;
            assert_eq!(status, StatusCode::CREATED, "{saved}");
        } else {
            assert!(reply["errors"]["attachment"]
                .as_str()
                .unwrap()
                .contains("16:9"));
        }
    }
}
