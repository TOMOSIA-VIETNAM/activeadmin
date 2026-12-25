//! Choices that follow another field.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Choosing, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{
    categories, categories_resource, category, context, product_tags, products, tags_field, App,
    PRODUCTS,
};

const TRIPS: &str = "/admin/api/resources/trips";

mod towns {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "towns")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub region: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod trips {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "trips")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub region: Option<String>,
        pub town_id: Option<i64>,
        pub stop: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn region() -> Field {
    Field::select("region", &[("north", "North"), ("south", "South")])
}

fn region_of(choosing: &Choosing) -> Option<String> {
    let record = choosing.record.as_ref()?;
    record["region"].as_str().map(str::to_string)
}

fn town() -> Field {
    Field::belongs_to("town_id", "towns", "name")
        .depends_on(&["region"])
        .choices_where(|choosing| {
            let region = region_of(&choosing);
            async move { Condition::all().add_option(region.map(|r| towns::Column::Region.eq(r))) }
        })
}

/// Stops are named after their region; all of them where there's no record.
/// A region's `yard` is only said for a record.
fn stop() -> Field {
    Field::select_from("stop", |choosing| {
        let region = region_of(&choosing);
        async move {
            let mut stops: Vec<_> = ["north", "south"]
                .iter()
                .filter(|r| region.as_deref().is_none_or(|chosen| chosen == **r))
                .map(|r| (format!("{r}-gate"), format!("{r} gate")))
                .collect();
            if let Some(region) = region {
                stops.push((format!("{region}-yard"), format!("{region} yard")));
            }
            stops
        }
    })
    .depends_on(&["region"])
}

fn trips_resource(fields: Vec<Field>) -> Resource {
    let resource = Resource::new::<trips::Entity, trips::ActiveModel>("trips", "Trips");
    fields.into_iter().fold(resource, Resource::field)
}

fn active_admin(trips: Resource) -> ActiveAdmin {
    let towns = Resource::new::<towns::Entity, towns::ActiveModel>("towns", "Towns")
        .field(Field::text("name"))
        .field(Field::text("region"));
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(towns)
        .resource(trips)
        .authorize(|_, _| async { true })
}

async fn database() -> AppContext {
    let ctx = context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    ctx.db
        .execute(&schema.create_table_from_entity(towns::Entity))
        .await
        .unwrap();
    ctx.db
        .execute(&schema.create_table_from_entity(trips::Entity))
        .await
        .unwrap();
    ctx.db
        .execute_unprepared(
            "INSERT INTO towns (id, name, region) VALUES (1, 'Hill', 'north'), (2, 'Bay', 'south')",
        )
        .await
        .unwrap();
    ctx
}

async fn app() -> App {
    let ctx = database().await;
    let fields = vec![Field::text("name"), region(), town(), stop()];
    let router = active_admin(trips_resource(fields))
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

fn trip(region: &str, town: i64, stop: &str) -> Value {
    json!({ "name": "A", "region": region, "town_id": town, "stop": stop })
}

async fn refused(app: &App, method: &str, url: &str, body: Value, fields: &[&str]) {
    let (status, reply) = match method {
        "post" => app.post(url, body.clone()).await,
        "put" => app.put(url, body.clone()).await,
        _ => app.patch(url, body.clone()).await,
    };
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}: {reply}");
    let named: Vec<_> = reply["errors"].as_object().unwrap().keys().collect();
    assert_eq!(named, fields, "{body}: {reply}");
}

#[tokio::test]
async fn a_choice_must_suit_what_it_depends_on() {
    let app = app().await;
    let (status, row) = app.post(TRIPS, trip("north", 1, "north-gate")).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");

    refused(
        &app,
        "post",
        TRIPS,
        trip("north", 2, "north-gate"),
        &["town_id"],
    )
    .await;
    refused(
        &app,
        "post",
        TRIPS,
        trip("north", 1, "south-gate"),
        &["stop"],
    )
    .await;
    // Nothing to choose from while the region is blank.
    let blank = json!({ "name": "B", "town_id": 1, "stop": "north-gate" });
    refused(&app, "post", TRIPS, blank, &["stop", "town_id"]).await;
    let (status, row) = app.post(TRIPS, json!({ "name": "B" })).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
}

#[tokio::test]
async fn what_is_only_offered_for_a_record_can_be_saved() {
    let app = app().await;
    let (status, row) = app.post(TRIPS, trip("north", 1, "north-yard")).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    refused(
        &app,
        "post",
        TRIPS,
        trip("north", 1, "south-yard"),
        &["stop"],
    )
    .await;
}

#[tokio::test]
async fn changing_what_it_depends_on_checks_a_choice_again() {
    let app = app().await;
    let (_, row) = app.post(TRIPS, trip("north", 1, "north-gate")).await;
    let url = format!("{TRIPS}/{}", row["id"]);

    // Though neither was sent.
    let moved = json!({ "region": "south" });
    refused(&app, "patch", &url, moved, &["stop", "town_id"]).await;
    let mut kept = row.clone();
    kept["region"] = json!("south");
    refused(&app, "put", &url, kept, &["stop", "town_id"]).await;

    let (status, row) = app.patch(&url, trip("south", 2, "south-gate")).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["town_id"], 2);
}

#[tokio::test]
async fn a_locked_choice_keeps_what_it_follows_from_moving() {
    let ctx = database().await;
    let fields = vec![Field::text("name"), region(), town().readonly_on_edit()];
    let router = active_admin(trips_resource(fields))
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let (status, row) = app
        .post(
            TRIPS,
            json!({ "name": "A", "region": "north", "town_id": 1 }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let url = format!("{TRIPS}/{}", row["id"]);
    refused(
        &app,
        "patch",
        &url,
        json!({ "region": "south" }),
        &["town_id"],
    )
    .await;
    let (status, row) = app.patch(&url, json!({ "name": "B" })).await;
    assert_eq!(status, StatusCode::OK, "{row}");
}

/// Published products can't be tagged `Aloe`. `ann` only sees the categories
/// whose names start with `A`.
async fn tagged_app() -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(product_tags::Entity);
    ctx.db.execute(&table).await.unwrap();
    let tags = tags_field(("product_id", "category_id"))
        .depends_on(&["status"])
        .choices_where(|choosing| {
            let published = choosing.record.is_some_and(|r| r["status"] == "published");
            async move {
                Condition::all().add_option(published.then(|| categories::Column::Name.ne("Aloe")))
            }
        });
    let products = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::select(
            "status",
            &[("draft", "Draft"), ("published", "Published")],
        ))
        .field(tags);
    let categories = categories_resource().rows(|_, pid| async move {
        match pid.as_str() {
            "ann" => Rows::Where(Condition::all().add(categories::Column::Name.starts_with("A"))),
            _ => Rows::All,
        }
    });
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products)
        .resource(categories)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

#[tokio::test]
async fn linked_records_are_checked_again_and_unseen_ones_kept() {
    let app = tagged_app().await;
    let apple = category(&app, "Apple").await;
    let aloe = category(&app, "Aloe").await;
    let zinc = category(&app, "Zinc").await;
    let body = json!({ "name": "A", "price": 1, "status": "draft", "tags": [apple, aloe, zinc] });
    let (status, row) = app.post(PRODUCTS, body).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let url = format!("{PRODUCTS}/{}", row["id"]);

    let publish = json!({ "status": "published" });
    let (status, reply) = app.as_user("ann", "PATCH", &url, Some(publish)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reply}");
    assert!(reply["errors"]["tags"].is_string(), "{reply}");

    // What `ann` can't see stays, without being asked about.
    let publish = json!({ "status": "published", "tags": [apple] });
    let (status, reply) = app.as_user("ann", "PATCH", &url, Some(publish)).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let (_, saved) = app.get(&url).await;
    assert_eq!(saved["tags"], json!([apple, zinc]), "{saved}");
}

#[tokio::test]
async fn a_choice_out_of_sight_keeps_what_it_follows_from_moving() {
    let ctx = database().await;
    let hidden = town().visible_if(|_, pid| async move { pid == "boss" });
    let fields = vec![Field::text("name"), region(), hidden];
    let router = active_admin(trips_resource(fields))
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let body = json!({ "name": "A", "region": "north", "town_id": 1 });
    let id = app.boss_creates(TRIPS, body).await;
    let url = format!("{TRIPS}/{id}");

    let moved = json!({ "region": "south" });
    let (status, reply) = app.as_user("ann", "PATCH", &url, Some(moved)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reply}");
    let named: Vec<_> = reply["errors"].as_object().unwrap().keys().collect();
    assert_eq!(named, ["region"], "{reply}");

    let renamed = json!({ "name": "B", "region": "north" });
    let (status, reply) = app.as_user("ann", "PATCH", &url, Some(renamed)).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
}

#[tokio::test]
async fn the_form_is_offered_what_suits_what_it_says() {
    let app = app().await;
    let towns = format!("{TRIPS}/options/town_id");
    let stops = format!("{TRIPS}/options/stop");
    let (status, offered) = app.get(&format!("{towns}?with.region=south")).await;
    assert_eq!(status, StatusCode::OK, "{offered}");
    assert_eq!(offered, json!([{ "id": 2, "label": "Bay" }]));
    let (_, offered) = app.get(&format!("{stops}?with.region=north")).await;
    assert_eq!(
        offered,
        json!([
            { "id": "north-gate", "label": "north gate" },
            { "id": "north-yard", "label": "north yard" },
        ])
    );
    for url in [&towns, &stops] {
        for blank in ["", "?with.region=", "?with.region=east"] {
            let (_, offered) = app.get(&format!("{url}{blank}")).await;
            assert_eq!(offered, json!([]), "{url}{blank}");
        }
    }
    // A filter offers every one.
    let (_, all) = app.get(&format!("{towns}?any=1")).await;
    assert_eq!(all.as_array().unwrap().len(), 2, "{all}");
    let meta = app.get("/admin/api/meta").await.1;
    let fields = &meta["resources"][1]["fields"];
    assert_eq!(fields[3]["depends_on"], json!(["region"]));
    assert_eq!(fields[3]["options"].as_array().unwrap().len(), 2, "{meta}");
}

#[tokio::test]
async fn dependencies_that_cannot_work_are_refused_at_boot() {
    let ctx = database().await;
    let plain = || Field::select_from("stop", |_| async { Vec::new() });
    let fields = |field: Field| vec![Field::text("name"), region(), field];
    for (resource, wrong) in [
        (
            trips_resource(fields(Field::text("stop").depends_on(&["region"]))),
            "needs a `select_from`",
        ),
        (
            trips_resource(fields(plain().depends_on(&["nothing"]))),
            "`nothing`",
        ),
        (
            trips_resource(fields(plain().depends_on(&["name"]))),
            "`name`",
        ),
        (
            trips_resource(vec![
                plain().depends_on(&["region"]),
                Field::select_from("region", |_| async { Vec::new() }).depends_on(&["stop"]),
            ]),
            "circle",
        ),
        (
            trips_resource(fields(stop())).bulk_editable(&["stop"]),
            "in bulk",
        ),
        (
            trips_resource(vec![region().inline_editable(), stop()]),
            "others depending",
        ),
    ] {
        let error = active_admin(resource)
            .mount(Router::new(), &ctx)
            .expect_err("mounted");
        assert!(error.to_string().contains(wrong), "{error}");
    }
}
