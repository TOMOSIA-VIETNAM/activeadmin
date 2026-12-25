//! A list shown as a tree.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Realtime, Resource, Rows};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema, Set};
use serde_json::{json, Value};

use crate::support::{admin_changes, context, App};

mod topics {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "topics")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i32,
        pub name: String,
        pub parent_id: Option<i32>,
        pub position: Option<i32>,
        pub owner: String,
        pub deleted_at: Option<DateTimeWithTimeZone>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod folders {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "folders")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub name: String,
        pub parent_id: Option<Uuid>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    #[async_trait::async_trait]
    impl ActiveModelBehavior for ActiveModel {
        async fn before_save<C: ConnectionTrait>(
            mut self,
            _: &C,
            insert: bool,
        ) -> Result<Self, DbErr> {
            if insert {
                self.id = sea_orm::Set(Uuid::new_v4());
            }
            Ok(self)
        }
    }
}

const TOPICS: &str = "/admin/api/resources/topics";
const FOLDERS: &str = "/admin/api/resources/folders";

fn topics() -> Resource {
    Resource::new::<topics::Entity, topics::ActiveModel>("topics", "Topics")
        .title("name")
        .field(Field::text("name").searchable())
        .field(Field::belongs_to("parent_id", "topics", "name"))
        .field(Field::number("position"))
        .field(Field::text("owner").default("admin"))
        .soft_delete("deleted_at")
        .tree("parent_id")
        .tree_order("position")
}

/// Everyone but `staff` and `viewer` reaches every row; they reach their own.
fn limited() -> Resource {
    topics()
        .rows(|_, pid| async move {
            match pid.as_str() {
                "staff" | "viewer" => Condition::all()
                    .add(topics::Column::Owner.ne("boss"))
                    .into(),
                _ => Rows::All,
            }
        })
        .authorize_record(|_, pid, action, row| async move {
            action == activeadmin::Action::Read || pid != "staff" || row["name"] != "Fixed"
        })
        .authorize(|_, pid, action| async move {
            pid != "viewer" || action == activeadmin::Action::Read
        })
}

async fn app(resource: Resource) -> (App, AppContext) {
    app_telling(resource, Realtime::new()).await
}

async fn app_telling(resource: Resource, realtime: Realtime) -> (App, AppContext) {
    let ctx = context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(topics::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .realtime_with(realtime)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

async fn add(ctx: &AppContext, name: &str, parent: Option<i32>, position: i32, owner: &str) -> i32 {
    topics::ActiveModel {
        name: Set(name.into()),
        parent_id: Set(parent),
        position: Set(Some(position)),
        owner: Set(owner.into()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .unwrap()
    .id
}

async fn level(app: &App, user: &str, query: &str) -> Value {
    let url = format!("{TOPICS}/tree{query}");
    let (status, body) = app.send("GET", &url, Some(user), None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

async fn titles(app: &App, user: &str, parent: Option<i32>) -> Vec<String> {
    let query = parent.map_or_else(String::new, |id| format!("?parent={id}"));
    level(app, user, &query).await["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["_title"].as_str().unwrap().to_string())
        .collect()
}

async fn move_as(app: &App, user: &str, id: i32, body: Value) -> (StatusCode, Value) {
    let url = format!("{TOPICS}/{id}/move");
    app.send("POST", &url, Some(user), Some(body), None).await
}

async fn stored(ctx: &AppContext, id: i32) -> topics::Model {
    use sea_orm::EntityTrait;
    topics::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn levels_load_one_at_a_time_in_order_and_capped() {
    let (app, ctx) = app(topics()).await;
    let second = add(&ctx, "Second", None, 2, "admin").await;
    let first = add(&ctx, "First", None, 1, "admin").await;
    add(&ctx, "Child", Some(first), 1, "admin").await;
    for at in 0..101 {
        add(&ctx, &format!("Leaf {at:03}"), Some(second), at, "admin").await;
    }

    let top = level(&app, "admin", "").await;
    let rows = top["rows"].as_array().unwrap();
    assert_eq!(titles(&app, "admin", None).await, ["First", "Second"]);
    assert_eq!(rows[0]["children"], 1);
    assert_eq!(rows[1]["children"], 101);
    assert_eq!(top["more"], false);
    assert!(rows[0].get("parent_id").is_none());

    let below = level(&app, "admin", &format!("?parent={second}")).await;
    assert_eq!(below["rows"].as_array().unwrap().len(), 100);
    assert_eq!(below["more"], true);
    let rest = level(&app, "admin", &format!("?parent={second}&offset=100")).await;
    assert_eq!(rest["rows"][0]["_title"], "Leaf 100");
    assert_eq!(rest["more"], false);

    let (status, _) = app.get(&format!("{TOPICS}/tree?parent=999999")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = app.get(&format!("{TOPICS}/tree?scope=nope")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(
        meta["resources"][0]["tree"],
        json!({"parent": "parent_id", "movable": true, "ordered": true, "default": false})
    );
}

#[tokio::test]
async fn a_child_of_a_record_out_of_reach_shows_at_the_top_without_naming_it() {
    let (app, ctx) = app(limited()).await;
    let hidden = add(&ctx, "Secret", None, 1, "boss").await;
    let orphan = add(&ctx, "Orphan", Some(hidden), 1, "admin").await;
    let open = add(&ctx, "Open", None, 2, "admin").await;
    let trashed = add(&ctx, "Gone", None, 3, "admin").await;
    add(&ctx, "Left", Some(trashed), 2, "admin").await;
    add(&ctx, "Unseen", Some(open), 1, "boss").await;
    app.delete(&format!("{TOPICS}/{trashed}")).await;

    let top = level(&app, "staff", "").await;
    assert_eq!(
        titles(&app, "staff", None).await,
        ["Orphan", "Open", "Left"]
    );
    assert_eq!(top["rows"][1]["children"], 0);
    let text = top.to_string();
    assert!(
        !text.contains("Secret") && !text.contains("parent"),
        "{text}"
    );
    let (status, _) = app
        .send(
            "GET",
            &format!("{TOPICS}/tree?parent={hidden}"),
            Some("staff"),
            None,
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Reordering it at the top keeps the parent nobody showed them.
    let (status, body) = move_as(
        &app,
        "staff",
        orphan,
        json!({"parent": null, "after": open}),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(stored(&ctx, orphan).await.parent_id, Some(hidden));
    assert_eq!(
        titles(&app, "staff", None).await,
        ["Open", "Orphan", "Left"]
    );

    // Nor can anything be moved under a record out of reach.
    let (status, body) =
        move_as(&app, "staff", open, json!({"parent": hidden, "from": null})).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["errors"]["parent_id"].is_string(), "{body}");
    let (status, _) = app
        .send(
            "PATCH",
            &format!("{TOPICS}/{open}"),
            Some("staff"),
            Some(json!({"parent_id": hidden})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn moves_change_parent_and_order_together_and_are_remembered() {
    let (app, ctx) = app(topics()).await;
    let a = add(&ctx, "A", None, 1, "admin").await;
    let b = add(&ctx, "B", None, 2, "admin").await;
    let c = add(&ctx, "C", Some(b), 1, "admin").await;
    let d = add(&ctx, "D", Some(b), 2, "admin").await;

    let (status, body) = move_as(&app, "admin", a, json!({"parent": b, "before": d})).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(titles(&app, "admin", Some(b)).await, ["C", "A", "D"]);
    let moved = stored(&ctx, a).await;
    assert_eq!((moved.parent_id, moved.position), (Some(b), Some(2)));
    assert_eq!(stored(&ctx, c).await.position, Some(1));
    assert_eq!(stored(&ctx, d).await.position, Some(3));

    let (_, history) = app.get(&format!("{TOPICS}/{a}/history")).await;
    assert_eq!(
        history[0]["changes"],
        json!({"parent_id": [null, b], "position": [1, 2]}),
        "{history}"
    );

    // Out again, to the end.
    let (status, body) = move_as(&app, "admin", a, json!({"parent": null, "from": b})).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(titles(&app, "admin", None).await, ["B", "A"]);

    // Where it was shown before is stale now.
    let (status, _) = move_as(&app, "admin", a, json!({"parent": b, "from": b})).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = move_as(&app, "admin", a, json!({"parent": null, "before": c})).await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn no_way_of_saving_closes_a_circle() {
    let (app, ctx) = app(limited()).await;
    let top = add(&ctx, "Top", None, 1, "admin").await;
    let middle = add(&ctx, "Middle", Some(top), 1, "boss").await;
    let bottom = add(&ctx, "Bottom", Some(middle), 1, "admin").await;

    for parent in [top, middle, bottom] {
        let (status, body) =
            move_as(&app, "admin", top, json!({"parent": parent, "from": null})).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(body["errors"]["parent_id"].is_string(), "{body}");
        let (status, body) = app
            .patch(&format!("{TOPICS}/{top}"), json!({"parent_id": parent}))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    // The way round goes through a record this user can't see.
    let (status, body) = app
        .send(
            "PATCH",
            &format!("{TOPICS}/{top}"),
            Some("staff"),
            Some(json!({"parent_id": bottom})),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(stored(&ctx, top).await.parent_id, None);

    // Two moves that would each be fine alone.
    let left = add(&ctx, "Left", None, 2, "admin").await;
    let right = add(&ctx, "Right", None, 3, "admin").await;
    let (one, two) = tokio::join!(
        move_as(&app, "admin", left, json!({"parent": right})),
        move_as(&app, "admin", right, json!({"parent": left})),
    );
    assert!(
        one.0.is_client_error() != two.0.is_client_error(),
        "{one:?} {two:?}"
    );
    let (left, right) = (stored(&ctx, left).await, stored(&ctx, right).await);
    assert!(left.parent_id.is_none() || right.parent_id.is_none());
}

#[tokio::test]
async fn moving_follows_permissions() {
    let (app, ctx) = app(limited()).await;
    let a = add(&ctx, "A", None, 1, "admin").await;
    let fixed = add(&ctx, "Fixed", None, 2, "admin").await;
    let b = add(&ctx, "B", None, 3, "admin").await;

    let (status, _) = move_as(&app, "viewer", a, json!({"parent": b})).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = move_as(&app, "staff", fixed, json!({"parent": b})).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // Making room would change a record they may not.
    let (status, _) = move_as(&app, "staff", b, json!({"parent": null, "before": fixed})).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(stored(&ctx, fixed).await.position, Some(2));
    assert_eq!(stored(&ctx, b).await.position, Some(3));
    let top = level(&app, "staff", "").await;
    assert_eq!(top["rows"][1]["_can"]["update"], false);
}

#[tokio::test]
async fn a_field_they_may_not_see_or_write_holds_the_move() {
    let resource = Resource::new::<topics::Entity, topics::ActiveModel>("topics", "Topics")
        .title("name")
        .field(Field::text("name"))
        .field(
            Field::belongs_to("parent_id", "topics", "name")
                .visible_if(|_, pid| async move { pid == "admin" }),
        )
        .field(Field::number("position"))
        .field(Field::text("owner").default("admin"))
        .tree("parent_id");
    let (app, ctx) = app(resource).await;
    let a = add(&ctx, "A", None, 1, "admin").await;
    let b = add(&ctx, "B", None, 2, "admin").await;
    let (status, _) = app
        .send("GET", &format!("{TOPICS}/tree"), Some("staff"), None, None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = move_as(&app, "staff", a, json!({"parent": b})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, meta) = app
        .send("GET", "/admin/api/meta", Some("staff"), None, None)
        .await;
    assert!(meta["resources"][0].get("tree").is_none());
    // Without `tree_order`, there's no place to ask for.
    let (status, body) = move_as(&app, "admin", a, json!({"parent": null, "before": b})).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (status, _) = move_as(&app, "admin", a, json!({"parent": b})).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_dropdown_shows_the_tree_and_leaves_out_what_cant_be_chosen() {
    let (app, ctx) = app(limited()).await;
    let other = add(&ctx, "Other", None, 2, "admin").await;
    let top = add(&ctx, "Top", None, 1, "admin").await;
    let middle = add(&ctx, "Middle", Some(top), 1, "boss").await;
    add(&ctx, "Bottom", Some(middle), 1, "admin").await;
    add(&ctx, "Side", Some(other), 1, "admin").await;
    let options = format!("{TOPICS}/options/parent_id");
    let shown = |body: &Value| {
        body.as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    c["label"].as_str().unwrap().to_string(),
                    c["depth"].as_u64().unwrap(),
                )
            })
            .collect::<Vec<_>>()
    };
    let (_, all) = app.get(&options).await;
    assert_eq!(
        shown(&all),
        [
            ("Top".into(), 0),
            ("Middle".into(), 1),
            ("Bottom".into(), 2),
            ("Other".into(), 0),
            ("Side".into(), 1)
        ]
    );
    let (_, editing) = app.get(&format!("{options}?record={top}")).await;
    assert_eq!(shown(&editing), [("Other".into(), 0), ("Side".into(), 1)]);
    let (_, searched) = app.get(&format!("{options}?record={top}&q=o")).await;
    assert_eq!(searched.as_array().unwrap().len(), 1, "{searched}");
    // What's below a record they can't see is still below the one above it.
    let (_, staff) = app
        .send(
            "GET",
            &format!("{options}?record={top}"),
            Some("staff"),
            None,
            None,
        )
        .await;
    assert_eq!(shown(&staff), [("Other".into(), 0), ("Side".into(), 1)]);
}

#[tokio::test]
async fn uuid_records_make_a_tree_too() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(folders::Entity))
        .await
        .unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(
            Resource::new::<folders::Entity, folders::ActiveModel>("folders", "Folders")
                .title("name")
                .field(Field::text("name"))
                .field(Field::belongs_to("parent_id", "folders", "name"))
                .tree("parent_id")
                .default_view_type("tree"),
        )
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (_, top) = app.post(FOLDERS, json!({"name": "Top"})).await;
    let top = top["id"].as_str().unwrap().to_string();
    let (_, leaf) = app.post(FOLDERS, json!({"name": "Leaf"})).await;
    let leaf = leaf["id"].as_str().unwrap().to_string();
    let (status, body) = app
        .post(&format!("{FOLDERS}/{leaf}/move"), json!({"parent": top}))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let (_, roots) = app.get(&format!("{FOLDERS}/tree")).await;
    assert_eq!(roots["rows"].as_array().unwrap().len(), 1, "{roots}");
    assert_eq!(roots["rows"][0]["children"], 1);
    let (status, _) = app
        .post(&format!("{FOLDERS}/{top}/move"), json!({"parent": leaf}))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, choices) = app
        .get(&format!("{FOLDERS}/options/parent_id?record={top}"))
        .await;
    assert_eq!(choices, json!([]));
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["tree"]["default"], true);
}

#[tokio::test]
async fn mount_refuses_a_tree_it_cant_keep() {
    let ctx = context().await;
    let base = || {
        Resource::new::<topics::Entity, topics::ActiveModel>("topics", "Topics")
            .field(Field::text("name"))
            .field(Field::number("position"))
    };
    let parent = || Field::belongs_to("parent_id", "topics", "name");
    for (resource, said) in [
        (base().tree("parent_id"), "editable `belongs_to`"),
        (
            base().field(parent().readonly()).tree("parent_id"),
            "editable `belongs_to`",
        ),
        (
            base().field(Field::number("parent_id")).tree("parent_id"),
            "editable `belongs_to`",
        ),
        (
            base()
                .field(Field::belongs_to("parent_id", "others", "name"))
                .tree("parent_id"),
            "editable `belongs_to`",
        ),
        (
            base().field(parent()).tree_order("position"),
            "needs `tree`",
        ),
        (
            base().field(parent()).tree("parent_id").tree_order("name"),
            "`tree_order` needs",
        ),
        (
            base()
                .field(parent())
                .tree("parent_id")
                .reorderable("position"),
            "`reorderable`",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .err()
            .map(|error| error.to_string())
            .expect(said);
        assert!(error.contains(said), "{said}: {error}");
    }
}

#[tokio::test]
async fn a_bulk_edit_closes_no_circle_either() {
    let (app, ctx) = app(topics().bulk_editable(&["parent_id"])).await;
    let top = add(&ctx, "Top", None, 1, "admin").await;
    let below = add(&ctx, "Below", Some(top), 1, "admin").await;
    let (status, body) = app
        .post(
            &format!("{TOPICS}/bulk"),
            json!({ "ids": [top], "changes": { "parent_id": below } }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["saved"], 0, "{body}");
    assert_eq!(body["failed"].as_array().unwrap().len(), 1, "{body}");
    assert_eq!(stored(&ctx, top).await.parent_id, None);
}

#[tokio::test]
async fn open_panels_are_told_of_a_move() {
    let (realtime, announced) = crate::support::announcements();
    let (app, ctx) = app_telling(topics(), realtime).await;
    let a = add(&ctx, "A", None, 1, "admin").await;
    let b = add(&ctx, "B", None, 2, "admin").await;
    let (status, body) = move_as(&app, "admin", b, json!({"parent": a})).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert!(announced.take().contains(&format!("topics/{b}")));
}
