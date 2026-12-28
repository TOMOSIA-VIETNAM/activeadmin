//! Files, money, records, choices, formatted text and lists among the fields of
//! the items of a repeater.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, FileAction, Resource, Rows};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{
    admin_changes, categories, categories_resource, category, context, page, App,
};

const ALBUMS: &str = "/admin/api/resources/albums";

pub mod albums {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "albums")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub shots: Option<Json>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// `viewer` may not upload a photo, `keeper` may not delete one, `reader` may
/// not download one.
fn shots() -> Field {
    Field::repeater(
        "shots",
        [
            Field::text("caption"),
            Field::file("photo")
                .accept(&[".txt"])
                .max_size(100)
                .authorize_files(|_, pid, action| async move {
                    !matches!(
                        (pid.as_str(), action),
                        ("viewer", FileAction::Upload)
                            | ("keeper", FileAction::Delete)
                            | ("reader", FileAction::Download)
                    )
                }),
            Field::files("more"),
            Field::money("price").currency_in("currency"),
            Field::select("currency", &[("VND", "VND"), ("USD", "USD")]),
            Field::belongs_to("owner_id", "categories", "name"),
            Field::select_from("shelf", |choosing| async move {
                let mut shelves = vec![("low".to_string(), "Low".to_string())];
                if choosing.user_pid == "admin" {
                    shelves.push(("high".to_string(), "High".to_string()));
                }
                shelves
            }),
            Field::rich_text("story"),
            Field::repeater(
                "tags",
                [
                    Field::text("word").required(),
                    Field::text("url").max_len(5),
                    Field::file("icon"),
                ],
            )
            .max(2),
        ],
    )
}

fn resource() -> Resource {
    Resource::new::<albums::Entity, albums::ActiveModel>("albums", "Albums")
        .field(Field::text("name"))
        .field(shots())
        .exportable()
}

fn active_admin() -> ActiveAdmin {
    // `admin` reaches every category, anyone else those starting with "A".
    let categories = categories_resource().rows(|_, pid| async move {
        if pid == "admin" {
            Rows::All
        } else {
            Condition::all()
                .add(categories::Column::Name.starts_with("A"))
                .into()
        }
    });
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource())
        .resource(categories)
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
}

async fn app() -> (App, AppContext) {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(albums::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let router = active_admin().mount(Router::new(), &ctx).unwrap();
    (App { router }, ctx)
}

async fn upload(app: &App, field: &str, name: &str) -> String {
    let url = format!("{ALBUMS}/uploads/{field}?filename={name}");
    let (status, _, body) = app.raw("POST", &url, "admin", name.into()).await;
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["path"].as_str().unwrap().to_string()
}

async fn in_storage(ctx: &AppContext, path: &str) -> bool {
    ctx.storage
        .download::<Vec<u8>>(std::path::Path::new(path))
        .await
        .is_ok()
}

async fn create(app: &App, shots: Value) -> String {
    let (status, row) = app
        .post(ALBUMS, json!({ "name": "A", "shots": shots }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    format!("{ALBUMS}/{}", row["id"])
}

#[tokio::test]
async fn a_file_of_an_item_is_uploaded_to_its_own_address_and_downloaded() {
    let (app, _) = app().await;
    let photo = upload(&app, "shots.photo", "a.txt").await;
    assert!(photo.starts_with("station/albums/shots.photo/"), "{photo}");
    let icon = upload(&app, "shots.tags.icon", "i.png").await;
    let record = create(
        &app,
        json!([{ "photo": photo, "tags": [{ "word": "w", "icon": icon }] }]),
    )
    .await;

    for (field, path, content) in [
        ("shots.photo", &photo, "a.txt"),
        ("shots.tags.icon", &icon, "i.png"),
    ] {
        let url = format!("{record}/files/{field}?path={path}");
        let (status, headers, body) = app.raw("GET", &url, "admin", Vec::new()).await;
        assert_eq!(status, StatusCode::OK, "{field}");
        assert_eq!(body, content.as_bytes());
        assert_eq!(headers["content-type"], "application/octet-stream");
    }
    // Only what that field holds on this record.
    for wrong in [
        format!("{record}/files/shots.photo?path={icon}"),
        format!("{record}/files/shots.photo?path=secrets.env"),
        format!("{record}/files/shots.caption"),
    ] {
        let status = app.raw("GET", &wrong, "admin", Vec::new()).await.0;
        assert_eq!(status, StatusCode::NOT_FOUND, "{wrong}");
    }
    let url = format!("{record}/files/shots.photo?path={photo}");
    let status = app.raw("GET", &url, "reader", Vec::new()).await.0;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn an_items_file_is_held_to_its_fields_rules() {
    let (app, _) = app().await;
    let url = |field: &str, name: &str| format!("{ALBUMS}/uploads/{field}?filename={name}");
    for (field, user, name, size, expected) in [
        (
            "shots.photo",
            "admin",
            "a.pdf",
            1,
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            "shots.photo",
            "admin",
            "a.txt",
            101,
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        ("shots.photo", "viewer", "a.txt", 1, StatusCode::FORBIDDEN),
        ("shots.caption", "admin", "a.txt", 1, StatusCode::NOT_FOUND),
        ("shots", "admin", "a.txt", 1, StatusCode::NOT_FOUND),
        ("shots.nope", "admin", "a.txt", 1, StatusCode::NOT_FOUND),
    ] {
        let (status, _, _) = app
            .raw("POST", &url(field, name), user, vec![b'a'; size])
            .await;
        assert_eq!(status, expected, "{field} {user} {name} {size}");
    }

    // A path that wasn't uploaded to this field, a top one included.
    let icon = upload(&app, "shots.tags.icon", "i.png").await;
    for path in ["secrets.env", icon.as_str()] {
        let (status, body) = app
            .post(ALBUMS, json!({ "name": "A", "shots": [{ "photo": path }] }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{path}: {body}");
        assert!(body["errors"]["shots.0.photo"].is_string(), "{body}");
    }

    let photo = upload(&app, "shots.photo", "a.txt").await;
    let new = json!({ "name": "A", "shots": [{ "photo": photo }] });
    let (status, body) = app
        .send("POST", ALBUMS, Some("viewer"), Some(new), None)
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shots"].is_string(), "{body}");
}

#[tokio::test]
async fn files_follow_their_items() {
    let (app, ctx) = app().await;
    let one = upload(&app, "shots.photo", "one.txt").await;
    let two = upload(&app, "shots.photo", "two.txt").await;
    let extra = upload(&app, "shots.more", "extra.txt").await;
    let icon = upload(&app, "shots.tags.icon", "i.png").await;
    let shots = json!([
        { "photo": one, "more": [extra], "tags": [{ "word": "w", "icon": icon }] },
        { "photo": two },
    ]);
    let record = create(&app, shots.clone()).await;
    let shared = create(&app, json!([{ "photo": two }])).await;

    // In another order, and left out of a replacement: nothing goes.
    let swapped = json!([shots[1], shots[0]]);
    let (status, body) = app
        .send(
            "PATCH",
            &record,
            Some("keeper"),
            Some(json!({ "shots": swapped })),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, row) = app.put(&record, json!({ "name": "B" })).await;
    assert_eq!(row["shots"][1]["photo"], one.as_str());
    for path in [&one, &two, &extra, &icon] {
        assert!(in_storage(&ctx, path).await, "{path}");
    }

    let removed = json!({ "shots": [swapped[0]] });
    let (status, body) = app
        .send(
            "PATCH",
            &record,
            Some("keeper"),
            Some(removed.clone()),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shots"].is_string(), "{body}");

    let (status, body) = app.patch(&record, removed).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    for path in [&one, &extra, &icon] {
        assert!(!in_storage(&ctx, path).await, "{path}");
    }
    // Both records hold the second photo.
    assert!(in_storage(&ctx, &two).await);
    app.delete(&record).await;
    assert!(in_storage(&ctx, &two).await);
    app.delete(&shared).await;
    assert!(!in_storage(&ctx, &two).await);
}

#[tokio::test]
async fn a_file_the_app_stored_stays_on_its_item() {
    let (app, ctx) = app().await;
    let path = "imports/x.txt";
    ctx.storage
        .upload(std::path::Path::new(path), &"kept".into())
        .await
        .unwrap();
    // As the app itself might have saved it.
    let row = albums::ActiveModel {
        name: sea_orm::Set("A".to_string()),
        shots: sea_orm::Set(Some(json!([{ "photo": path }, { "caption": "b" }]))),
        ..Default::default()
    };
    let row = sea_orm::ActiveModelTrait::insert(row, &ctx.db)
        .await
        .unwrap();
    let url = format!("{ALBUMS}/{}", row.id);

    let shots = json!([{ "caption": "b" }, { "photo": path, "caption": "a" }]);
    let (status, body) = app.patch(&url, json!({ "shots": shots })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // Only where it already is.
    let new = json!({ "name": "B", "shots": [{ "photo": path }] });
    assert_eq!(
        app.post(ALBUMS, new).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    for shots in [
        json!([{ "photo": "imports/other.txt" }]),
        json!([{ "tags": [{ "word": "w", "icon": path }] }]),
    ] {
        let (status, body) = app.patch(&url, json!({ "shots": shots })).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    let (status, body) = app.patch(&url, json!({ "shots": [] })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(in_storage(&ctx, path).await);
}

#[tokio::test]
async fn pictures_in_an_items_formatted_text_are_kept_served_and_swept() {
    let (_, mut ctx) = app().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    let active_admin = || {
        let resource = Resource::new::<albums::Entity, albums::ActiveModel>("albums", "Albums")
            .field(Field::text("name"))
            .field(Field::repeater(
                "shots",
                [Field::rich_text("story").pictures()],
            ));
        ActiveAdmin::new("Test")
            .open_by_default()
            .path("/staff")
            .resource(resource)
            .authorize(|_, _| async { true })
    };
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let albums = "/staff/api/resources/albums";
    let mut urls = Vec::new();
    for _ in 0..2 {
        let url = format!("{albums}/uploads/shots.story?filename=a.png");
        let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
        let (status, _, body) = app.raw("POST", &url, "admin", png).await;
        assert_eq!(status, StatusCode::CREATED);
        let body: Value = serde_json::from_slice(&body).unwrap();
        urls.push(body["path"].as_str().unwrap().to_string());
    }
    let (held, loose) = (&urls[0], &urls[1]);
    assert!(
        held.starts_with("/staff/pictures/albums/shots.story/"),
        "{held}"
    );
    let story = format!("<p><img src=\"{held}\"></p>");
    let (status, row) = app
        .post(
            albums,
            json!({ "name": "A", "shots": [{ "story": story }] }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["shots"][0]["story"], story.as_str());

    let now = std::time::Duration::ZERO;
    assert_eq!(
        active_admin()
            .delete_unused_uploads(activeadmin::context_of(&ctx), now)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        app.raw("GET", held, "admin", Vec::new()).await.0,
        StatusCode::OK
    );
    assert_eq!(
        app.raw("GET", loose, "admin", Vec::new()).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn the_sweep_keeps_what_items_hold() {
    let (app, ctx) = app().await;
    let held = upload(&app, "shots.tags.icon", "held.png").await;
    let loose = upload(&app, "shots.tags.icon", "loose.png").await;
    create(&app, json!([{ "tags": [{ "word": "w", "icon": held }] }])).await;
    let now = std::time::Duration::ZERO;
    assert_eq!(
        active_admin()
            .delete_unused_uploads(activeadmin::context_of(&ctx), now)
            .await
            .unwrap(),
        1
    );
    assert!(in_storage(&ctx, &held).await);
    assert!(!in_storage(&ctx, &loose).await);
}

#[tokio::test]
async fn a_list_inside_an_item_names_its_errors_by_every_position() {
    let (app, _) = app().await;
    let fine = json!({ "word": "w" });
    let shots = json!([
        {},
        { "tags": [fine, fine, fine] },
        { "tags": [{ "word": "", "url": "too long" }] },
        { "tags": "x" },
    ]);
    let (status, body) = app
        .post(ALBUMS, json!({ "name": "A", "shots": shots }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let errors = &body["errors"];
    for key in [
        "shots.1.tags",
        "shots.2.tags.0.word",
        "shots.2.tags.0.url",
        "shots.3.tags",
    ] {
        assert!(errors[key].is_string(), "{key}: {body}");
    }
    assert_eq!(errors.as_object().unwrap().len(), 4, "{body}");
}

#[tokio::test]
async fn money_and_formatted_text_of_an_item_are_checked_and_cleaned() {
    let (app, _) = app().await;
    let (status, body) = app
        .post(
            ALBUMS,
            json!({ "name": "A", "shots": [{ "price": "12.5" }] }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shots.0.price"].is_string(), "{body}");

    let story = "<p onclick=\"x()\">Hi <strong>you</strong></p><script>bad()</script>";
    let record = create(
        &app,
        json!([{ "price": "1250", "currency": "USD", "story": story }]),
    )
    .await;
    let (_, row) = app.get(&record).await;
    assert_eq!(row["shots"][0]["price"], 1250);
    let kept = row["shots"][0]["story"].as_str().unwrap();
    assert!(kept.contains("<strong>you</strong>"), "{kept}");
    assert!(!kept.contains("onclick") && !kept.contains("bad"), "{kept}");

    let (_, meta) = app.get("/admin/api/meta").await;
    let albums = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "albums")
        .unwrap();
    assert_eq!(
        albums["fields"][1]["items"][3]["decimals"]["USD"], 2,
        "{albums}"
    );
}

#[tokio::test]
async fn an_item_may_only_choose_what_the_user_may() {
    let (app, _) = app().await;
    let apples = category(&app, "Apples").await;
    let boats = category(&app, "Boats").await;
    let url = format!("{ALBUMS}/options/shots.owner_id");
    let (_, offered) = app.send("GET", &url, Some("ann"), None, None).await;
    assert_eq!(offered, json!([{ "id": apples, "label": "Apples" }]));

    let shots = json!([{ "owner_id": apples }, { "owner_id": boats }, { "owner_id": 999 }]);
    let new = json!({ "name": "A", "shots": shots });
    let (status, body) = app.send("POST", ALBUMS, Some("ann"), Some(new), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shots.1.owner_id"].is_string(), "{body}");
    assert!(body["errors"]["shots.2.owner_id"].is_string(), "{body}");
    assert!(body["errors"]["shots.0.owner_id"].is_null(), "{body}");
    let (status, body) = app
        .post(
            ALBUMS,
            json!({ "name": "A", "shots": [{ "owner_id": "no" }] }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");

    let shots = json!([{ "shelf": "high" }]);
    let new = json!({ "name": "A", "shots": shots });
    let (status, body) = app.send("POST", ALBUMS, Some("ann"), Some(new), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shots.0.shelf"].is_string(), "{body}");

    // What a record already holds may stay, wherever its item moves to.
    let record = create(
        &app,
        json!([{ "owner_id": boats, "shelf": "high" }, { "caption": "c" }]),
    )
    .await;
    let kept = json!({ "shots": [{ "caption": "c" }, { "owner_id": boats, "shelf": "high" }] });
    let (status, body) = app
        .send("PATCH", &record, Some("ann"), Some(kept), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let url = format!("{ALBUMS}/options/shots.shelf?record={}", body["id"]);
    let (_, shelves) = app.send("GET", &url, Some("ann"), None, None).await;
    assert_eq!(shelves.as_array().unwrap().len(), 2, "{shelves}");
}

#[tokio::test]
async fn items_read_by_name_on_the_page_in_the_csv_and_in_the_history() {
    let (app, _) = app().await;
    let apples = category(&app, "Apples").await;
    let photo = upload(&app, "shots.photo", "a.txt").await;
    let record = create(
        &app,
        json!([{
            "owner_id": apples, "price": 1250, "currency": "USD", "shelf": "low",
            "story": "<p>Hi</p>", "photo": photo, "tags": [{ "word": "red" }],
        }]),
    )
    .await;
    let (_, row) = app.get(&record).await;
    assert_eq!(
        row["_labels"]["shots.owner_id"][apples.to_string()],
        "Apples",
        "{row}"
    );
    assert!(row["shots"][0].get("_labels").is_none(), "{row}");

    let (_, csv) = page(&app, &format!("{ALBUMS}/export")).await;
    for said in [
        "owner_id: Apples",
        "price: 12.50 USD",
        "shelf: Low",
        "story: Hi",
        "photo: a.txt",
        "tags: [word: red]",
    ] {
        assert!(csv.contains(said), "{said}: {csv}");
    }

    let shots = json!([{ "story": "<p>Bye</p>", "photo": photo }]);
    app.patch(&record, json!({ "shots": shots })).await;
    let (_, history) = app.get(&format!("{record}/history")).await;
    let change = &history[0]["changes"]["shots"];
    assert_eq!(change[0][0]["story"], "Hi", "{history}");
    assert_eq!(change[1][0]["story"], "Bye", "{history}");
    // Like files and formatted text of the record, it can't be taken back.
    assert_ne!(history[0]["revertible"], true, "{history}");
}

#[tokio::test]
async fn refuses_item_fields_that_would_not_be_held_to() {
    let (_, ctx) = app().await;
    let list = |item: Field| Field::repeater("shots", [item]);
    let deep = list(Field::repeater(
        "a",
        [Field::repeater(
            "b",
            [Field::repeater("c", [Field::text("d")])],
        )],
    ));
    for (field, why) in [
        (deep, "3 deep at most"),
        (list(Field::text("a.b")), "can't have `.`"),
        (
            list(Field::text("a").visible_if(|_, _| async { true })),
            "visible_if",
        ),
        (list(Field::file("a").readonly()), "readonly"),
        (list(Field::money("a")), "currency"),
        (
            list(Field::text("a").accept(&[".txt"])),
            "only a file field",
        ),
        (
            list(Field::belongs_to("a", "nowhere", "name")),
            "no resource",
        ),
        (
            list(Field::belongs_to("a", "categories", "name").can_create()),
            "can_create",
        ),
        (
            list(Field::repeater("a", [Field::json("b")])),
            "can't be a Json",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                Resource::new::<albums::Entity, albums::ActiveModel>("albums", "Albums")
                    .field(field),
            )
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains(why), "{why}: {error}");
    }
}

/// An app of `resource` with one category, `Apples`, and that category's id.
async fn app_of(resource: Resource) -> (App, AppContext, i64) {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(albums::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let apples = category(&app, "Apples").await;
    (app, ctx, apples)
}

fn owned() -> Field {
    Field::repeater(
        "shots",
        [Field::belongs_to("owner_id", "categories", "name")],
    )
}

fn albums_of(fields: Vec<Field>) -> Resource {
    let resource = Resource::new::<albums::Entity, albums::ActiveModel>("albums", "Albums");
    fields.into_iter().fold(resource, Resource::field)
}

#[tokio::test]
async fn a_list_hidden_on_a_record_names_nothing_it_points_to() {
    let list = owned().visible_when(|row| row["name"] != "hide");
    let (app, _, apples) = app_of(albums_of(vec![Field::text("name"), list]).exportable()).await;
    let shots = json!([{ "owner_id": apples }]);
    let shown = create(&app, shots.clone()).await;
    let (_, row) = app.get(&shown).await;
    assert_eq!(
        row["_labels"]["shots.owner_id"][apples.to_string()],
        "Apples"
    );

    app.patch(&shown, json!({ "name": "hide" })).await;
    for url in [shown.as_str(), ALBUMS] {
        let (_, body) = app.get(url).await;
        assert!(!body.to_string().contains("Apples"), "{url}: {body}");
    }
    let (_, csv) = page(&app, &format!("{ALBUMS}/export")).await;
    assert_eq!(csv.lines().nth(1), Some("1,hide,"), "{csv}");
}

#[tokio::test]
async fn names_in_a_list_go_only_where_the_list_does() {
    let list = owned()
        .hide_on_show()
        .hide_on_form()
        .show_on_preview()
        .optional();
    let fields = vec![Field::text("name"), list, Field::preview()];
    let (app, ctx, apples) = app_of(albums_of(fields)).await;
    // The form doesn't have the list, so the app saves it.
    let row = albums::ActiveModel {
        name: sea_orm::Set("A".to_string()),
        shots: sea_orm::Set(Some(json!([{ "owner_id": apples }]))),
        ..Default::default()
    };
    let row = sea_orm::ActiveModelTrait::insert(row, &ctx.db)
        .await
        .unwrap();
    let row = format!("{ALBUMS}/{}", row.id);
    for url in [row.as_str(), ALBUMS] {
        let (_, body) = app.get(url).await;
        assert!(!body.to_string().contains("Apples"), "{url}: {body}");
    }
    let (status, preview) = app.get(&format!("{row}/preview")).await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(
        preview["row"]["_labels"]["shots.owner_id"][apples.to_string()],
        "Apples",
        "{preview}"
    );
}
