//! A list of blocks of several types, each with fields of its own.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Block, Field, FileAction, Resource, Rows};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DbBackend, EntityTrait, Schema, Set,
};
use serde_json::{json, Value};

use crate::repeater_fields::albums;
use crate::support::{
    admin_changes, categories, categories_resource, category, context, page, App,
};

const ALBUMS: &str = "/admin/api/resources/albums";

fn content() -> Field {
    Field::blocks("shots")
        .block("heading", [Field::text("text").required().max_len(10)])
        .block(
            "quote",
            Block::new([
                // The same key as the heading's, with rules of its own.
                Field::textarea("text"),
                Field::belongs_to("owner_id", "categories", "name"),
            ])
            .label("Pull quote")
            .icon("message")
            .item_title("text"),
        )
        .block(
            "gallery",
            [
                Field::file("cover"),
                Field::repeater("photos", [Field::file("src"), Field::rich_text("story")]),
            ],
        )
}

fn resource(field: Field) -> Resource {
    Resource::new::<albums::Entity, albums::ActiveModel>("albums", "Albums")
        .field(Field::text("name"))
        .field(field)
        .exportable()
}

async fn app_of(field: Field) -> (App, AppContext) {
    let mut ctx = context().await;
    ctx.storage = loco_rs::storage::Storage::single(loco_rs::storage::drivers::mem::new()).into();
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(albums::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource(field))
        .resource(categories_resource())
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

async fn create(app: &App, shots: Value) -> String {
    let (status, row) = app
        .post(ALBUMS, json!({ "name": "A", "shots": shots }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    format!("{ALBUMS}/{}", row["id"])
}

async fn upload(app: &App, field: &str, name: &str) -> String {
    let url = format!("{ALBUMS}/uploads/{field}?filename={name}");
    let (status, _, body) = app.raw("POST", &url, "admin", name.into()).await;
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["path"].as_str().unwrap().to_string()
}

/// A record as the app stored it when `video` was still a type of block.
async fn with_a_removed_type(ctx: &AppContext) -> String {
    let row = albums::ActiveModel {
        name: Set("A".to_string()),
        shots: Set(Some(json!([
            { "type": "heading", "data": { "text": "One", "note": "sekrit" } },
            { "type": "video", "data": { "url": "sekrit" } },
        ]))),
        ..Default::default()
    };
    format!("{ALBUMS}/{}", row.insert(&ctx.db).await.unwrap().id)
}

async fn stored(ctx: &AppContext) -> Value {
    let row = albums::Entity::find().one(&ctx.db).await.unwrap().unwrap();
    row.shots.unwrap_or_default()
}

#[tokio::test]
async fn each_block_is_checked_by_the_fields_of_its_type() {
    let (app, ctx) = app_of(content()).await;
    let long = "a much longer line";
    create(
        &app,
        json!([
            { "type": "heading", "data": { "text": "Hi", "extra": 1 } },
            { "type": "quote", "data": { "text": long } },
        ]),
    )
    .await;
    assert_eq!(
        stored(&ctx).await,
        json!([
            { "type": "heading", "data": { "text": "Hi" } },
            { "type": "quote", "data": { "text": long, "owner_id": null } },
        ])
    );

    let shots = json!([
        { "type": "quote", "data": { "owner_id": 999 } },
        { "type": "heading", "data": { "text": long } },
        { "type": "heading" },
        { "type": "gallery", "data": { "photos": [{ "src": "secrets.env" }] } },
    ]);
    let (status, body) = app
        .post(ALBUMS, json!({ "name": "B", "shots": shots }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    for key in ["shots.1.text", "shots.2.text", "shots.3.photos.0.src"] {
        assert!(body["errors"][key].is_string(), "{key}: {body}");
    }
    // Records are looked up once the rest has passed.
    let shots = json!([{ "type": "quote", "data": { "owner_id": 999 } }]);
    let (status, body) = app
        .post(ALBUMS, json!({ "name": "B", "shots": shots }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shots.0.owner_id"].is_string(), "{body}");
}

#[tokio::test]
async fn an_unknown_type_is_refused_naming_the_field() {
    let (app, _) = app_of(content()).await;
    let record = create(&app, json!([])).await;
    for item in [
        json!({ "type": "video", "data": {} }),
        json!({ "data": {} }),
        json!({ "type": "video", "unavailable": true, "ref": "0000" }),
        json!("text"),
    ] {
        let shots = json!({ "name": "A", "shots": [item] });
        for (status, body) in [
            app.post(ALBUMS, shots.clone()).await,
            app.patch(&record, shots.clone()).await,
        ] {
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{item}: {body}");
            assert!(body["errors"]["shots"].is_string(), "{item}: {body}");
        }
    }
}

#[tokio::test]
async fn a_block_of_a_removed_type_is_kept_until_removed_and_never_shown() {
    let (app, ctx) = app_of(content()).await;
    let record = with_a_removed_type(&ctx).await;
    let video = stored(&ctx).await[1].clone();

    let (_, row) = app.get(&record).await;
    assert_eq!(
        row["shots"][0],
        json!({ "type": "heading", "data": { "text": "One" } })
    );
    let shown = row["shots"][1].clone();
    assert_eq!(shown["type"], "video");
    assert_eq!(shown["unavailable"], true);
    for url in [record.as_str(), ALBUMS] {
        let (_, body) = app.get(url).await;
        assert!(!body.to_string().contains("sekrit"), "{url}: {body}");
    }
    let (_, csv) = page(&app, &format!("{ALBUMS}/export")).await;
    assert!(
        csv.contains("Heading (text: One); video (unavailable)"),
        "{csv}"
    );
    assert!(!csv.contains("sekrit"), "{csv}");

    // Moved, and saved back as it was shown.
    let heading = json!({ "type": "heading", "data": { "text": "Two" } });
    let (status, body) = app
        .patch(&record, json!({ "shots": [shown, heading] }))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(stored(&ctx).await, json!([video, heading]));
    let (_, history) = app.get(&format!("{record}/history")).await;
    assert!(!history.to_string().contains("sekrit"), "{history}");

    // A replacement that leaves the list out keeps it.
    let (status, body) = app.put(&record, json!({ "name": "B" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(stored(&ctx).await[0], video);

    // Once, only as stored, and only on the record that holds it.
    let forged = json!({ "type": "video", "data": { "url": "other" } });
    for shots in [json!([shown, shown]), json!([forged])] {
        let (status, body) = app.patch(&record, json!({ "shots": shots })).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    let new = json!({ "name": "C", "shots": [shown] });
    assert_eq!(
        app.post(ALBUMS, new).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let (status, body) = app.patch(&record, json!({ "shots": [heading] })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(stored(&ctx).await, json!([heading]));
}

#[tokio::test]
async fn files_records_and_formatted_text_work_inside_blocks() {
    let (app, ctx) = app_of(content()).await;
    let apples = category(&app, "Apples").await;
    let cover = upload(&app, "shots.gallery.cover", "c.txt").await;
    let src = upload(&app, "shots.gallery.photos.src", "s.txt").await;
    let gallery = json!({ "type": "gallery", "data": {
        "cover": cover,
        "photos": [{ "src": src, "story": "<p>Hi<script>x</script></p>" }],
    } });
    let quote = json!({ "type": "quote", "data": { "text": "Q", "owner_id": apples } });
    let record = create(&app, json!([gallery, quote])).await;
    assert_eq!(
        stored(&ctx).await[0]["data"]["photos"][0]["story"],
        "<p>Hi</p>"
    );

    let (status, choices) = app
        .get(&format!("{ALBUMS}/options/shots.quote.owner_id"))
        .await;
    assert_eq!(status, StatusCode::OK, "{choices}");
    assert_eq!(choices[0]["id"], apples, "{choices}");
    let (_, row) = app.get(&record).await;
    assert_eq!(
        row["_labels"]["shots.quote.owner_id"][apples.to_string()],
        "Apples",
        "{row}"
    );
    for (field, path) in [
        ("shots.gallery.cover", &cover),
        ("shots.gallery.photos.src", &src),
    ] {
        let url = format!("{record}/files/{field}?path={path}");
        let status = app.raw("GET", &url, "admin", Vec::new()).await.0;
        assert_eq!(status, StatusCode::OK, "{field}");
    }
    let (_, csv) = page(&app, &format!("{ALBUMS}/export")).await;
    for said in [
        "Gallery (cover: ",
        "story: Hi",
        "Pull quote (text: Q, owner_id: Apples)",
    ] {
        assert!(csv.contains(said), "{said}: {csv}");
    }

    let (status, body) = app.patch(&record, json!({ "shots": [quote] })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, history) = app.get(&format!("{record}/history")).await;
    assert_eq!(
        history[0]["changes"]["shots"][0][0]["data"]["photos"][0]["story"], "Hi",
        "{history}"
    );
    for path in [cover, src] {
        let file = ctx
            .storage
            .download::<Vec<u8>>(std::path::Path::new(&path))
            .await;
        assert!(file.is_err(), "{path}");
    }
}

#[tokio::test]
async fn the_form_is_told_each_type_and_the_count_is_held() {
    let (app, _) = app_of(content().min(1).max(2)).await;
    let (_, meta) = app.get("/admin/api/meta").await;
    let albums = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "albums")
        .unwrap();
    let field = &albums["fields"][1];
    assert_eq!(field["kind"], "blocks", "{field}");
    let quote = &field["items"][1];
    assert_eq!(quote["key"], "quote");
    assert_eq!(quote["label"], "Pull quote");
    assert_eq!(quote["icon"], "message");
    assert_eq!(quote["item_title"], "text");
    assert_eq!(quote["items"][1]["kind"], "belongs_to");

    let heading = json!({ "type": "heading", "data": { "text": "a" } });
    for count in [0, 3] {
        let shots = vec![heading.clone(); count];
        let (status, body) = app
            .post(ALBUMS, json!({ "name": "A", "shots": shots }))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{count}: {body}");
        assert!(body["errors"]["shots"].is_string(), "{body}");
    }
}

#[tokio::test]
async fn refuses_blocks_that_cannot_work() {
    let ctx = context().await;
    let blocks = || Field::blocks("shots");
    let one = |field: Field| blocks().block("a", [field]);
    let text = || [Field::text("t")];
    for (field, why) in [
        (blocks(), "at least one"),
        (
            blocks().block("a", text()).block("a", text()),
            "name of its own",
        ),
        (blocks().block(" ", text()), "name of its own"),
        (blocks().block("a.b", text()), "can't have `.`"),
        (blocks().block("a", Vec::new()), "needs fields"),
        (one(Field::json("x")), "can't be a Json"),
        (one(Field::text("x").unique()), "unique"),
        (
            one(Field::text("x").visible_if(|_, _| async { true })),
            "visible_if",
        ),
        (one(Field::text("x").hide_on_show()), "hide_on_show"),
        (one(Field::text("x").hide_on_form()), "hide_on_form"),
        (
            one(Field::belongs_to("x", "nowhere", "name")),
            "no resource",
        ),
        (
            one(Field::blocks("x").block(
                "b",
                [Field::repeater(
                    "y",
                    [Field::repeater("z", [Field::text("t")])],
                )],
            )),
            "3 deep at most",
        ),
        (
            blocks().block("a", Block::new(text()).item_title("nope")),
            "item_title",
        ),
        (one(Field::text("x")).item_title("x"), "item_title"),
        (Field::text("name").block("a", text()), "only `blocks`"),
        (
            Field::repeater("shots", text()).block("a", text()),
            "only `blocks`",
        ),
        (one(Field::text("x")).step(2), "no `step`"),
        (Field::blocks("name").block("a", text()), "JSON"),
    ] {
        let resource =
            Resource::new::<albums::Entity, albums::ActiveModel>("albums", "Albums").field(field);
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains(why), "{why}: {error}");
    }
}

fn active_admin(field: Field, categories: Resource) -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource(field))
        .resource(categories)
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
}

async fn send(app: &App, method: &str, url: &str, user: &str, body: Value) -> (StatusCode, Value) {
    app.send(method, url, Some(user), Some(body), None).await
}

#[tokio::test]
async fn a_block_is_held_to_rows_and_file_rules() {
    let (admin, ctx) = app_of(content()).await;
    let apples = category(&admin, "Apples").await;
    let pears = category(&admin, "Pears").await;
    let field = Field::blocks("shots")
        .block(
            "quote",
            [Field::belongs_to("owner_id", "categories", "name")],
        )
        .block(
            "image",
            [
                Field::file("src").authorize_files(|_, pid, action| async move {
                    pid == "admin" || action == FileAction::Delete
                }),
            ],
        );
    // Anyone but `admin` reaches only the categories starting with "A".
    let categories = categories_resource().rows(|_, pid| async move {
        if pid == "admin" {
            Rows::All
        } else {
            Condition::all()
                .add(categories::Column::Name.starts_with("A"))
                .into()
        }
    });
    let router = active_admin(field, categories)
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };

    let quote = |id: i64| json!({ "type": "quote", "data": { "owner_id": id } });
    let new = json!({ "name": "A", "shots": [quote(apples), quote(pears)] });
    let (status, body) = send(&app, "POST", ALBUMS, "sam", new).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shots.1.owner_id"].is_string(), "{body}");

    let src = upload(&app, "shots.image.src", "a.txt").await;
    let image = json!({ "type": "image", "data": { "src": src } });
    let record = create(&app, json!([quote(pears), image])).await;
    let (_, body) = app.send("GET", &record, Some("sam"), None, None).await;
    assert!(!body.to_string().contains("Pears"), "{body}");

    let url = format!("{ALBUMS}/uploads/shots.image.src?filename=b.txt");
    let status = app.raw("POST", &url, "sam", b"b".to_vec()).await.0;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let url = format!("{record}/files/shots.image.src?path={src}");
    let status = app.raw("GET", &url, "sam", Vec::new()).await.0;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn blocks_hidden_or_locked_for_a_user_stay_so() {
    let field = content()
        .visible_if(|_, pid| async move { pid != "guest" })
        .editable_if(|_, pid| async move { pid == "admin" });
    let (app, ctx) = app_of(field).await;
    let shots = json!([{ "type": "heading", "data": { "text": "sekrit" } }]);
    let record = create(&app, shots).await;
    let changed = json!({ "shots": [{ "type": "heading", "data": { "text": "other" } }] });
    app.patch(&record, changed.clone()).await;
    let held = stored(&ctx).await;

    for user in ["guest", "sam"] {
        let (status, body) = send(&app, "PATCH", &record, user, json!({ "shots": [] })).await;
        assert_ne!(status, StatusCode::INTERNAL_SERVER_ERROR, "{user}: {body}");
        assert_eq!(stored(&ctx).await, held, "{user}");
    }
    for url in [
        record.clone(),
        format!("{record}/history"),
        ALBUMS.to_string(),
    ] {
        let (_, body) = app.send("GET", &url, Some("guest"), None, None).await;
        let body = body.to_string();
        assert!(
            !body.contains("sekrit") && !body.contains("other"),
            "{url}: {body}"
        );
    }
    let url = format!("{ALBUMS}/export");
    let csv = app.raw("GET", &url, "guest", Vec::new()).await.2;
    let csv = String::from_utf8(csv).unwrap();
    assert!(!csv.contains("other"), "{csv}");
}

#[tokio::test]
async fn a_type_declared_again_does_not_empty_a_block_shown_as_unavailable() {
    let (app, ctx) = app_of(content()).await;
    let record = with_a_removed_type(&ctx).await;
    let held = stored(&ctx).await;
    let (_, row) = app.get(&record).await;
    let shown = row["shots"].clone();

    let field = content().block("video", [Field::text("url")]);
    let router = active_admin(field, categories_resource())
        .mount(Router::new(), &ctx)
        .unwrap();
    let later = App { router };
    let (status, body) = later.patch(&record, json!({ "shots": shown })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(stored(&ctx).await[1], held[1]);
}

#[tokio::test]
async fn history_takes_back_a_removed_type_only_while_it_is_stored() {
    let (app, ctx) = app_of(content_without_files()).await;
    let record = with_a_removed_type(&ctx).await;
    let video = stored(&ctx).await[1].clone();
    let (_, row) = app.get(&record).await;
    let marker = row["shots"][1].clone();
    let heading = json!({ "type": "heading", "data": { "text": "Two" } });
    let revert = |app: &App| {
        let history = format!("{record}/history");
        let app = App {
            router: app.router.clone(),
        };
        async move {
            let (_, entries) = app.get(&history).await;
            let url = format!("{history}/{}/revert", entries[0]["id"]);
            app.post(&url, json!({})).await
        }
    };

    app.patch(&record, json!({ "shots": [heading, marker] }))
        .await;
    let (status, body) = revert(&app).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(stored(&ctx).await[1], video);

    app.patch(&record, json!({ "shots": [heading] })).await;
    let (status, body) = revert(&app).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(stored(&ctx).await, json!([heading]));
}

fn content_without_files() -> Field {
    Field::blocks("shots").block("heading", [Field::text("text")])
}
