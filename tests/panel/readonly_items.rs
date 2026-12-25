//! Read-only fields of the items of a list: whatever is sent, an item keeps
//! what it was stored with, and a new one has the default.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ActiveModelTrait, ConnectionTrait, DbBackend, EntityTrait, Schema, Set};
use serde_json::{json, Value};

use crate::repeater_fields::albums;
use crate::support::{context, App};

const ALBUMS: &str = "/admin/api/resources/albums";
const RECORD: &str = "/admin/api/resources/albums/1";

fn active_admin(shots: Field) -> ActiveAdmin {
    let resource = Resource::new::<albums::Entity, albums::ActiveModel>("albums", "Albums")
        .field(Field::text("name"))
        .field(shots);
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true })
}

/// An app with one record, holding `held`.
async fn app(shots: Field, held: Value) -> (App, AppContext) {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(albums::Entity);
    ctx.db.execute(&table).await.unwrap();
    let row = albums::ActiveModel {
        name: Set("A".to_string()),
        shots: Set(Some(held)),
        ..Default::default()
    };
    assert_eq!(row.insert(&ctx.db).await.unwrap().id, 1);
    let router = active_admin(shots).mount(Router::new(), &ctx).unwrap();
    (App { router }, ctx)
}

async fn stored(ctx: &AppContext, id: i64) -> Value {
    let row = albums::Entity::find_by_id(id).one(&ctx.db).await.unwrap();
    row.unwrap().shots.unwrap_or_default()
}

/// What a record of `shots` that holds `held` holds once `sent` is saved.
async fn saved(shots: Field, held: Value, sent: Value) -> Value {
    let (app, ctx) = app(shots, held).await;
    let (status, body) = app.patch(RECORD, json!({ "shots": sent })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    stored(&ctx, 1).await
}

fn notes() -> Field {
    Field::repeater(
        "shots",
        [
            Field::text("by").readonly().default("nobody"),
            Field::text("note"),
        ],
    )
}

fn note(by: &str, note: &str) -> Value {
    json!({ "by": by, "note": note })
}

fn two() -> Value {
    json!([note("ann", "1"), note("bob", "2")])
}

#[tokio::test]
async fn items_are_edited_moved_and_removed_with_their_own_values() {
    for sent in [
        json!([note("ann", "x"), note("bob", "2")]),
        json!([note("bob", "2"), note("ann", "x")]),
        json!([note("bob", "x")]),
    ] {
        assert_eq!(saved(notes(), two(), sent.clone()).await, sent);
    }
}

#[tokio::test]
async fn a_value_left_out_or_made_up_stays_as_it_was() {
    let sent = json!([{ "note": "x" }, note("me", "y")]);
    assert_eq!(
        saved(notes(), two(), sent).await,
        json!([note("ann", "x"), note("bob", "y")])
    );
    // One that says whose it is comes first.
    let sent = json!([{ "note": "new" }, note("ann", "1")]);
    assert_eq!(
        saved(notes(), json!([note("ann", "1")]), sent).await,
        json!([note("nobody", "new"), note("ann", "1")])
    );
}

#[tokio::test]
async fn a_new_item_or_a_copy_has_the_default() {
    let sent = json!([
        note("ann", "1"),
        note("ann", "copy"),
        note("bob", "2"),
        note("nobody", "new"),
        note("", "blank"),
        { "note": "none" },
    ]);
    assert_eq!(
        saved(notes(), two(), sent).await,
        json!([
            note("ann", "1"),
            note("nobody", "copy"),
            note("bob", "2"),
            note("nobody", "new"),
            note("nobody", "blank"),
            note("nobody", "none"),
        ])
    );
    // Nobody could fill in one that is required.
    let field = Field::repeater("shots", [Field::text("by").readonly().required()]);
    assert_eq!(
        saved(field, json!([]), json!([{ "by": "" }])).await,
        json!([{ "by": null }])
    );
}

#[tokio::test]
async fn a_value_no_stored_item_had_is_refused_in_an_added_one() {
    let (app, ctx) = app(notes(), two()).await;
    let sent = json!([note("ann", "1"), note("bob", "2"), note("boss", "3")]);
    let (status, body) = app.patch(RECORD, json!({ "shots": sent })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shots.2.by"].is_string(), "{body}");
    assert_eq!(stored(&ctx, 1).await, two());
}

#[tokio::test]
async fn a_new_record_has_only_defaults() {
    let (app, ctx) = app(notes(), two()).await;
    let new = json!({ "name": "B", "shots": [note("boss", "1"), { "note": "2" }] });
    let (status, body) = app.post(ALBUMS, new).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(
        stored(&ctx, 2).await,
        json!([note("nobody", "1"), note("nobody", "2")])
    );
}

#[tokio::test]
async fn a_datetime_is_read_only_until_editable() {
    let held = json!([{ "at": "2026-01-31T17:00:00Z" }]);
    let sent = json!([{ "at": "2030-01-01T00:00:00Z" }]);
    let field = Field::repeater("shots", [Field::datetime("at")]);
    assert_eq!(saved(field, held.clone(), sent.clone()).await, held);
    let field = Field::repeater("shots", [Field::datetime("at").editable()]);
    assert_eq!(saved(field, held, sent.clone()).await, sent);
}

#[tokio::test]
async fn values_are_known_however_they_are_written() {
    let field = || {
        Field::repeater(
            "shots",
            [Field::number("size").readonly(), Field::datetime("at")],
        )
    };
    // As a browser sends them back, and in another order.
    let held = json!([
        { "size": 10.0, "at": "2026-01-31T17:00:00" },
        { "size": 2.5, "at": null },
    ]);
    let sent = json!([
        { "size": 2.5, "at": "" },
        { "size": 10, "at": "2026-01-31T17:00:00Z" },
    ]);
    assert_eq!(
        saved(field(), held.clone(), sent).await,
        json!([held[1], held[0]])
    );
}

/// Groups that have nothing read-only but in the list inside.
fn groups() -> Field {
    Field::repeater("shots", [Field::text("title"), notes_in("notes")])
}

fn notes_in(key: &str) -> Field {
    Field::repeater(key, [Field::text("by").readonly(), Field::text("note")])
}

fn group(title: &str, notes: Value) -> Value {
    json!({ "title": title, "notes": notes })
}

#[tokio::test]
async fn lists_inside_keep_their_values_too() {
    let held = json!([
        group("a", json!([note("ann", "1"), note("bob", "2")])),
        group("b", json!([note("cat", "3")])),
        group("c", json!([note("dan", "4")])),
    ]);
    // Moved, renamed, and one changed inside where another was.
    let sent = json!([
        group("b", json!([note("cat", "x"), note("", "new")])),
        group("c", json!([note("dan", "4")])),
        group("z", json!([note("bob", "2")])),
    ]);
    let kept = json!([
        group(
            "b",
            json!([note("cat", "x"), { "by": null, "note": "new" }])
        ),
        sent[1],
        sent[2],
    ]);
    assert_eq!(saved(groups(), held.clone(), sent).await, kept);

    // Made up, left out, and taken twice.
    let sent = json!([
        group("a", json!([note("me", "1"), { "note": "2" }])),
        group("b", json!([note("cat", "3")])),
        group("c", json!([note("dan", "4")])),
        group("d", json!([note("cat", "3")])),
    ]);
    let kept = json!([
        held[0],
        held[1],
        held[2],
        group("d", json!([{ "by": null, "note": "3" }])),
    ]);
    assert_eq!(saved(groups(), held, sent).await, kept);
}

#[tokio::test]
async fn blocks_keep_their_values_too() {
    let field = || {
        Field::blocks("shots")
            .block("quote", [Field::text("by").readonly(), Field::text("note")])
            .block(
                "remark",
                [Field::text("by").readonly(), Field::text("note")],
            )
    };
    let block = |kind: &str, by: Value, note: &str| json!({ "type": kind, "data": { "by": by, "note": note } });
    let quote = block("quote", "ann".into(), "1");
    let remark = block("remark", "bob".into(), "2");
    let held = json!([quote, remark]);
    // In another order, with a copy, and with a value from the other type.
    let sent = json!([
        block("remark", "bob".into(), "x"),
        quote,
        block("remark", "bob".into(), "copy"),
    ]);
    assert_eq!(
        saved(field(), held.clone(), sent.clone()).await,
        json!([sent[0], quote, block("remark", Value::Null, "copy")])
    );

    let (app, ctx) = app(field(), held.clone()).await;
    let sent = json!([quote, remark, block("quote", "bob".into(), "3")]);
    let (status, body) = app.patch(RECORD, json!({ "shots": sent })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["shots.2.by"].is_string(), "{body}");
    assert_eq!(stored(&ctx, 1).await, held);
}

#[tokio::test]
async fn a_block_sent_back_whole_is_not_taken_again() {
    let quote = || Field::blocks("shots").block("quote", [Field::text("by").readonly()]);
    let other = Field::blocks("shots").block("other", [Field::text("x")]);
    let held = json!([{ "type": "quote", "data": { "by": "ann" } }]);
    let (before, ctx) = app(other, held.clone()).await;
    // Shown by a reference while its type wasn't declared.
    let shown = before.get(RECORD).await.1["shots"][0].clone();
    assert!(shown["ref"].is_string(), "{shown}");

    let router = active_admin(quote()).mount(Router::new(), &ctx).unwrap();
    let app = App { router };
    let sent = json!([shown, { "type": "quote", "data": { "by": "" } }, held[0]]);
    let (status, body) = app.patch(RECORD, json!({ "shots": sent })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(stored(&ctx, 1).await, held);
    let sent = json!([shown]);
    let (status, body) = app.patch(RECORD, json!({ "shots": sent })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(stored(&ctx, 1).await, held);
}

#[tokio::test]
async fn refuses_locks_an_item_would_not_be_held_to() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(albums::Entity);
    ctx.db.execute(&table).await.unwrap();
    for (part, why) in [
        (Field::text("a").readonly_on_edit(), "readonly_on_edit"),
        (Field::text("a").readonly_when(|_| true), "readonly_when"),
    ] {
        for field in [
            Field::repeater("shots", [part.clone()]),
            Field::blocks("shots").block("b", [part.clone()]),
        ] {
            let error = active_admin(field).mount(Router::new(), &ctx).unwrap_err();
            assert!(error.to_string().contains(why), "{why}: {error}");
        }
    }
}
