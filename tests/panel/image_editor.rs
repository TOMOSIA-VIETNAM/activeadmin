//! Pictures held to a shape, and the focal point kept beside them.

use activeadmin::Mount;
use std::io::Cursor;

use activeadmin::{
    Action, ActionResult, ActiveAdmin, CustomAction, Field, Resource, RestApi, RestToken,
};
use axum::{http::StatusCode, Router};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::{DynamicImage, ImageFormat};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{admin_changes, context, App};

const PHOTOS: &str = "/admin/api/resources/photos";
/// The same table, with no rule about the shape.
const LOOSE: &str = "/admin/api/resources/loose";

mod photos {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "photos")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub photo: Option<String>,
        pub focus: Option<String>,
        pub score: Option<i64>,
        pub title: String,
        pub shots: Option<Json>,
        pub blocks: Option<Json>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn resource(name: &str) -> Resource {
    Resource::new::<photos::Entity, photos::ActiveModel>(name, "Photos")
        .field(Field::text("name"))
        .field(Field::text("title").default("-"))
}

fn declared() -> Resource {
    resource("photos")
        .field(
            Field::file("photo")
                .aspect_ratio("16:9")
                .focal_point("focus")
                .visible_if(|_, pid| async move { pid != "guest" }),
        )
        .field(Field::files("shots").aspect_ratio("1:1"))
        .field(Field::repeater(
            "blocks",
            [Field::file("cover").aspect_ratio("16:9")],
        ))
        .avatar("photo")
        .record_images_on_index()
        .action(
            CustomAction::with_result("replace", "Replace", |_| async {
                Ok(ActionResult::success("Replaced".to_string()))
            })
            .field(Field::file("banner").aspect_ratio("16:9")),
        )
}

async fn app() -> App {
    app_with(None).await
}

async fn app_with(api: Option<RestApi>) -> App {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(photos::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let loose = resource("loose")
        .field(Field::file("photo"))
        .field(Field::files("shots"));
    let mut active_admin = ActiveAdmin::new("Test").open_by_default();
    if let Some(api) = api {
        active_admin = active_admin.rest_api(api);
    }
    let router = active_admin
        .resource(declared())
        .resource(loose)
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

fn picture(width: u32, height: u32) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    DynamicImage::new_rgb8(width, height)
        .write_to(&mut out, ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

async fn upload(app: &App, to: &str, field: &str, content: &[u8]) -> (StatusCode, Value) {
    let url = format!("{to}/uploads/{field}?filename=a.png");
    let (status, _, body) = app.raw("POST", &url, "admin", content.to_vec()).await;
    (status, serde_json::from_slice(&body).unwrap_or_default())
}

async fn uploaded(app: &App, to: &str, field: &str, content: &[u8]) -> String {
    let (status, body) = upload(app, to, field, content).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["path"].as_str().unwrap().to_string()
}

fn refused(reply: &(StatusCode, Value), field: &str, says: &str) {
    let (status, body) = reply;
    assert_eq!(*status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let message = body["errors"][field].as_str().unwrap_or_default();
    assert!(message.contains(says), "{field}: {body}");
}

#[tokio::test]
async fn an_upload_of_the_wrong_shape_is_refused() {
    let app = app().await;
    for wrong in [picture(160, 160), b"<svg/>".to_vec()] {
        let reply = upload(&app, PHOTOS, "photo", &wrong).await;
        refused(&reply, "photo", "16:9");
    }
    let reply = upload(&app, PHOTOS, "shots", &picture(16, 9)).await;
    refused(&reply, "shots", "1:1");
    let reply = upload(&app, PHOTOS, "blocks.cover", &picture(9, 16)).await;
    refused(&reply, "blocks.cover", "16:9");
    // A pixel of rounding is allowed.
    uploaded(&app, PHOTOS, "photo", &picture(100, 57)).await;
}

#[tokio::test]
async fn saving_checks_the_shape_however_the_file_got_there() {
    let app = app().await;
    let square = uploaded(&app, LOOSE, "photo", &picture(20, 20)).await;
    let wide = uploaded(&app, LOOSE, "shots", &picture(32, 18)).await;

    let reply = app
        .post(PHOTOS, json!({ "name": "A", "photo": square }))
        .await;
    refused(&reply, "photo", "16:9");
    let reply = app
        .post(PHOTOS, json!({ "name": "A", "shots": [wide] }))
        .await;
    refused(&reply, "shots", "1:1");
    let block = uploaded(&app, LOOSE, "photo", &picture(9, 16)).await;
    // A file of one field can't stand in for an item's.
    let reply = app
        .post(
            PHOTOS,
            json!({ "name": "A", "blocks": [{ "cover": block }] }),
        )
        .await;
    assert_eq!(reply.0, StatusCode::UNPROCESSABLE_ENTITY, "{}", reply.1);
    let cover = uploaded(&app, PHOTOS, "blocks.cover", &picture(32, 18)).await;
    let (status, row) = app
        .post(
            PHOTOS,
            json!({ "name": "A", "blocks": [{ "cover": cover }] }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");

    // What a record already holds keeps saving.
    let (status, row) = app
        .post(LOOSE, json!({ "name": "B", "photo": square }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let url = format!("{PHOTOS}/{}", row["id"]);
    let (status, row) = app
        .patch(&url, json!({ "name": "C", "photo": square }))
        .await;
    assert_eq!(status, StatusCode::OK, "{row}");

    let other = uploaded(&app, LOOSE, "photo", &picture(30, 30)).await;
    refused(
        &app.patch(&url, json!({ "photo": other })).await,
        "photo",
        "16:9",
    );
}

#[tokio::test]
async fn the_rest_api_is_held_to_the_shape_too() {
    let api = RestApi::new(|_, _| async {
        Some(
            RestToken::new("admin")
                .allow("photos", &[Action::Read, Action::Create])
                .session("session"),
        )
    })
    .resource("photos", &[Action::Read, Action::Create]);
    let app = app_with(Some(api)).await;
    let square = uploaded(&app, LOOSE, "photo", &picture(20, 20)).await;
    let url = "/admin/api/v1/resources/photos";
    let reply = app.post(url, json!({ "name": "A", "photo": square })).await;
    refused(&reply, "photo", "16:9");
}

#[tokio::test]
async fn an_action_takes_only_the_shape_it_asks_for() {
    let app = app().await;
    let (_, row) = app.post(PHOTOS, json!({ "name": "A" })).await;
    let send = |content: Vec<u8>| {
        json!({ "ids": [row["id"]],
            "files": { "banner": { "name": "a.png", "data": STANDARD.encode(content) } } })
    };
    let url = format!("{PHOTOS}/actions/replace");
    refused(
        &app.post(&url, send(picture(10, 10))).await,
        "banner",
        "16:9",
    );
    let (status, body) = app.post(&url, send(picture(32, 18))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn the_focal_point_is_checked_kept_and_shown() {
    let app = app().await;
    let path = uploaded(&app, PHOTOS, "photo", &picture(32, 18)).await;
    let record = |focus: &str| json!({ "name": "A", "photo": path, "focus": focus });
    for wrong in ["101 0", "left", "50"] {
        refused(&app.post(PHOTOS, record(wrong)).await, "focus", "0 to 100");
    }

    let (status, row) = app.post(PHOTOS, record("30, 70")).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["focus"], "30% 70%");
    let url = format!("{PHOTOS}/{}", row["id"]);

    // A replace that leaves it out keeps it.
    let (status, row) = app
        .put(&url, json!({ "name": "B", "title": "t", "photo": path }))
        .await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["focus"], "30% 70%");
    let shown = app.get(&url).await.1;
    assert_eq!(shown["_images"]["avatar"]["position"], "30% 70%", "{shown}");
    let list = app.get(PHOTOS).await.1;
    assert_eq!(list["rows"][0]["_images"]["avatar"]["position"], "30% 70%");

    let (_, row) = app.patch(&url, json!({ "focus": "" })).await;
    assert_eq!(row["focus"], Value::Null);
    let history = app.get(&format!("{url}/history")).await.1.to_string();
    assert!(history.contains("30% 70%"), "{history}");
}

#[tokio::test]
async fn the_focal_point_is_hidden_and_closed_with_its_picture() {
    let app = app().await;
    let path = uploaded(&app, PHOTOS, "photo", &picture(32, 18)).await;
    let record = json!({ "name": "A", "photo": path, "focus": "10 20" });
    let (_, row) = app.post(PHOTOS, record).await;
    let url = format!("{PHOTOS}/{}", row["id"]);

    let (status, seen) = app.as_user("guest", "GET", &url, None).await;
    assert_eq!(status, StatusCode::OK, "{seen}");
    assert!(!seen.to_string().contains("10% 20%"), "{seen}");
    let change = Some(json!({ "focus": "90 90" }));
    app.as_user("guest", "PATCH", &url, change).await;
    assert_eq!(app.get(&url).await.1["focus"], "10% 20%");
}

#[tokio::test]
async fn a_copy_takes_the_focal_point_only_with_its_picture() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(photos::Entity))
        .await
        .unwrap();
    for (left_out, copied) in [
        (&[][..], json!(["name", "title", "photo", "focus"])),
        (&["photo"][..], json!(["name", "title"])),
    ] {
        let photo = Field::file("photo").focal_point("focus");
        let router = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                resource("photos")
                    .field(photo)
                    .duplicable()
                    .duplicate_except(left_out),
            )
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap();
        let meta = App { router }.get("/admin/api/meta").await.1;
        assert_eq!(meta["resources"][0]["duplicate"], copied);
    }
}

#[tokio::test]
async fn picture_settings_that_cannot_work_are_refused_at_boot() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(photos::Entity))
        .await
        .unwrap();
    let photo = || Field::file("photo");
    for (field, wrong) in [
        (Field::text("name").image_editor(), "need a file field"),
        (Field::text("name").aspect_ratio("1:1"), "need a file field"),
        (
            Field::text("name").focal_point("focus"),
            "need a file field",
        ),
        (photo().aspect_ratio("16/9"), "`aspect_ratio` needs"),
        (photo().aspect_ratio("0:1"), "`aspect_ratio` needs"),
        (Field::files("shots").focal_point("focus"), "one picture"),
        (photo().focal_point("missing"), "no column `missing`"),
        (photo().focal_point("score"), "text column of its own"),
        // Can't be left empty.
        (photo().focal_point("title"), "text column of its own"),
        (photo().focal_point("photo"), "text column of its own"),
        (
            Field::repeater("blocks", [photo().focal_point("focus")]),
            "have a `focal_point`",
        ),
        (
            Field::repeater("blocks", [Field::text("a").image_editor()]),
            "need a file field",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                Resource::new::<photos::Entity, photos::ActiveModel>("photos", "Photos")
                    .field(field),
            )
            .mount(Router::new(), &ctx)
            .expect_err("mounted");
        assert!(error.to_string().contains(wrong), "{wrong}: {error}");
    }
    // The column is the picture's alone.
    let twice = resource("photos")
        .field(photo().focal_point("focus"))
        .field(Field::text("focus"));
    let action = resource("photos").action(
        CustomAction::with_result("a", "A", |_| async {
            Ok(ActionResult::success(String::new()))
        })
        .field(photo().focal_point("focus")),
    );
    for (resource, wrong) in [(twice, "text column of its own"), (action, "has no record")] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx)
            .expect_err("mounted");
        assert!(error.to_string().contains(wrong), "{error}");
    }
}
