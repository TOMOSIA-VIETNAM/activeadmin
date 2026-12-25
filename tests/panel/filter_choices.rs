//! Filters whose choices the app works out, and filters only some users see.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomFilter, Field, Resource};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, names, page, App};

const PARCELS: &str = "/admin/api/resources/parcels";

mod parcels {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "parcels")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub depot: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// Everyone gets the north depot, and `boss` the head office too.
fn depots() -> CustomFilter {
    CustomFilter::select_from(
        "at",
        "Depot",
        |choosing| {
            let mut depots = vec!["north"];
            if choosing.user_pid == "boss" {
                depots.push("head");
            }
            async move {
                depots
                    .into_iter()
                    .map(|d| (d.to_string(), format!("Depot {d}")))
                    .collect()
            }
        },
        |value| Condition::all().add(parcels::Column::Depot.eq(value)),
    )
}

fn resource(filters: Vec<CustomFilter>) -> Resource {
    let resource = Resource::new::<parcels::Entity, parcels::ActiveModel>("parcels", "Parcels")
        .field(Field::text("name"))
        .field(Field::text("depot"))
        .exportable();
    filters.into_iter().fold(resource, Resource::filter)
}

async fn app_with(filters: Vec<CustomFilter>) -> App {
    let ctx: AppContext = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(parcels::Entity);
    ctx.db.execute(&table).await.unwrap();
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource(filters))
        .authorize(|_, _| async { true });
    let app = App {
        router: active_admin.mount(Router::new(), &ctx).unwrap(),
    };
    for (name, depot) in [("A", "north"), ("B", "head")] {
        app.boss_creates(PARCELS, json!({ "name": name, "depot": depot }))
            .await;
    }
    app
}

async fn get(app: &App, user: &str, url: &str) -> (StatusCode, Value) {
    app.as_user(user, "GET", url, None).await
}

#[tokio::test]
async fn the_choices_are_those_of_the_user_asking() {
    let app = app_with(vec![depots()]).await;
    for (user, count) in [("ann", 1), ("boss", 2)] {
        let (_, meta) = get(&app, user, "/admin/api/meta").await;
        let choices = &meta["resources"][0]["filters"][0]["choices"];
        assert_eq!(choices.as_array().unwrap().len(), count, "{user}: {meta}");
        assert_eq!(choices[0]["label"], "Depot north");
    }
}

#[tokio::test]
async fn a_value_offered_to_someone_else_is_refused() {
    let app = app_with(vec![depots()]).await;
    let (status, list) = get(&app, "boss", &format!("{PARCELS}?f.at=head")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["B"]);

    for url in [
        format!("{PARCELS}?f.at=head"),
        format!("{PARCELS}?f.at=moon"),
    ] {
        let (status, body) = get(&app, "ann", &url).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{url}: {body}");
        assert!(body["errors"]["at"].is_string(), "{body}");
    }
    let (status, list) = get(&app, "ann", &format!("{PARCELS}?f.at=north")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["A"]);
}

#[tokio::test]
async fn the_csv_takes_the_same_filter() {
    let app = app_with(vec![depots()]).await;
    let (_, text) = page(&app, &format!("{PARCELS}/export?f.at=north")).await;
    assert_eq!(text.lines().count(), 2, "{text}");
}

#[tokio::test]
async fn a_filter_hidden_from_a_user_does_not_exist_for_them() {
    let hidden = CustomFilter::text("starts", "Starts with", |text| {
        Condition::all().add(parcels::Column::Name.starts_with(text))
    })
    .visible_if(|_, pid| async move { pid == "boss" });
    let app = app_with(vec![hidden]).await;

    let (_, meta) = get(&app, "boss", "/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["filters"][0]["key"], "starts");
    let (status, list) = get(&app, "boss", &format!("{PARCELS}?f.starts=A")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["A"]);

    let (_, meta) = get(&app, "ann", "/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["filters"], json!([]));
    for url in [
        format!("{PARCELS}?f.starts=A"),
        format!("{PARCELS}/export?f.starts=A"),
    ] {
        let (status, body) = get(&app, "ann", &url).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{url}: {body}");
        assert!(body["errors"]["starts"].is_string(), "{body}");
    }
}

#[tokio::test]
async fn refuses_a_default_for_choices_not_known_at_boot() {
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource(vec![depots().default("north")]));
    let error = active_admin
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(error.contains("select_from"), "{error}");
}

#[tokio::test]
async fn several_choices_the_app_works_out_are_checked_against_the_user() {
    let depots = CustomFilter::multi_select_from(
        "at",
        "Depot",
        |choosing| {
            let mut depots = vec!["north"];
            if choosing.user_pid == "boss" {
                depots.push("head");
            }
            async move {
                depots
                    .into_iter()
                    .map(|d| (d.to_string(), d.to_string()))
                    .collect()
            }
        },
        |picked| {
            picked.iter().fold(Condition::any(), |any, depot| {
                any.add(parcels::Column::Depot.eq(*depot))
            })
        },
    );
    let app = app_with(vec![depots]).await;

    let (_, meta) = get(&app, "boss", "/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["filters"][0]["many"], true);
    for (user, url, expected) in [
        ("boss", "f.at=head", vec!["B"]),
        ("boss", "f.at=north,head", vec!["B", "A"]),
        ("ann", "f.at=north", vec!["A"]),
    ] {
        let (status, list) = get(&app, user, &format!("{PARCELS}?{url}")).await;
        assert_eq!(status, StatusCode::OK, "{user} {url}: {list}");
        assert_eq!(names(&list), expected, "{user} {url}");
    }
    // One that wasn't offered to them spoils the lot.
    for url in ["f.at=north,head", "f.at=head", "f.at=north,"] {
        let (status, body) = get(&app, "ann", &format!("{PARCELS}?{url}")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{url}: {body}");
    }
}

fn kind() -> CustomFilter {
    CustomFilter::multi_select("kind", "Kind", &[("a", "Kind A"), ("b", "Kind B")], |_| {
        Condition::all()
    })
}

fn starts() -> CustomFilter {
    CustomFilter::text("starts", "Starts with", |text| {
        Condition::all().add(parcels::Column::Name.starts_with(text))
    })
}

#[tokio::test]
async fn a_filter_waits_for_another_to_hold_a_value() {
    let waiting = starts().shown_when("kind", &["a"]);
    let app = app_with(vec![kind(), waiting]).await;

    let (_, meta) = get(&app, "boss", "/admin/api/meta").await;
    let filters = &meta["resources"][0]["filters"];
    assert_eq!(
        filters[1]["when"],
        json!({ "key": "kind", "values": ["a"] })
    );
    assert_eq!(filters[0]["when"], Value::Null);

    for (query, status, expected) in [
        ("f.starts=A&f.kind=a", StatusCode::OK, vec!["A"]),
        // Any one of those picked will do.
        ("f.starts=A&f.kind=b,a", StatusCode::OK, vec!["A"]),
        (
            "f.starts=A&f.kind=b",
            StatusCode::UNPROCESSABLE_ENTITY,
            vec![],
        ),
        ("f.starts=A", StatusCode::UNPROCESSABLE_ENTITY, vec![]),
        // Blank is not set, so there is nothing to refuse.
        ("f.starts=", StatusCode::OK, vec!["B", "A"]),
    ] {
        let (got, list) = get(&app, "boss", &format!("{PARCELS}?{query}")).await;
        assert_eq!(got, status, "{query}: {list}");
        if status == StatusCode::OK {
            assert_eq!(names(&list), expected, "{query}");
        } else {
            assert!(list["errors"]["starts"].is_string(), "{list}");
        }
    }
    let (status, _) = get(&app, "boss", &format!("{PARCELS}/export?f.starts=A")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn a_column_filter_may_wait_on_a_filter_of_your_own() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(parcels::Entity);
    ctx.db.execute(&table).await.unwrap();
    let resource = Resource::new::<parcels::Entity, parcels::ActiveModel>("parcels", "Parcels")
        .field(Field::text("name"))
        .field(Field::text("depot").filter_shown_when("kind", &["a"]))
        .filter(kind());
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true });
    let app = App {
        router: active_admin.mount(Router::new(), &ctx).unwrap(),
    };
    app.boss_creates(PARCELS, json!({ "name": "A", "depot": "north" }))
        .await;

    let (_, meta) = get(&app, "boss", "/admin/api/meta").await;
    let fields = &meta["resources"][0]["fields"];
    assert_eq!(
        fields[1]["filter_when"],
        json!({ "key": "kind", "values": ["a"] })
    );
    assert_eq!(fields[1]["filterable"], true);
    for (query, status) in [
        ("f.depot=nor&f.kind=a", StatusCode::OK),
        ("f.depot=nor", StatusCode::UNPROCESSABLE_ENTITY),
        ("f.depot=nor&f.kind=b", StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        let (got, body) = get(&app, "boss", &format!("{PARCELS}?{query}")).await;
        assert_eq!(got, status, "{query}: {body}");
    }
}

#[tokio::test]
async fn refuses_a_wait_that_cannot_be_met() {
    let ctx = context().await;
    let ranged = || Field::number("id").filterable();
    let build = |fields: Vec<Field>, filters: Vec<CustomFilter>| {
        let resource = Resource::new::<parcels::Entity, parcels::ActiveModel>("parcels", "Parcels")
            .field(Field::text("name"));
        let resource = fields.into_iter().fold(resource, Resource::field);
        let resource = filters.into_iter().fold(resource, Resource::filter);
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
    };
    let cases: Vec<(&str, ActiveAdmin)> = vec![
        (
            "no such filter",
            build(vec![], vec![starts().shown_when("nope", &["a"])]),
        ),
        (
            "itself",
            build(vec![], vec![starts().shown_when("starts", &["a"])]),
        ),
        (
            "no value",
            build(vec![], vec![kind(), starts().shown_when("kind", &[])]),
        ),
        (
            "blank value",
            build(vec![], vec![kind(), starts().shown_when("kind", &[""])]),
        ),
        (
            "a value the other never holds",
            build(vec![], vec![kind(), starts().shown_when("kind", &["c"])]),
        ),
        (
            "a value the column never holds",
            build(
                vec![Field::boolean("depot").filterable()],
                vec![starts().shown_when("depot", &["yes"])],
            ),
        ),
        (
            "not filterable",
            build(vec![], vec![starts().shown_when("name", &["a"])]),
        ),
        (
            "a range",
            build(vec![ranged()], vec![starts().shown_when("id", &["1"])]),
        ),
        (
            "a circle",
            build(
                vec![],
                vec![
                    kind().shown_when("starts", &["A"]),
                    starts().shown_when("kind", &["a"]),
                ],
            ),
        ),
    ];
    for (what, active_admin) in cases {
        let error = active_admin.mount(Router::new(), &ctx);
        assert!(error.is_err(), "{what} should be refused");
        assert!(
            error.unwrap_err().to_string().contains("shown_when"),
            "{what}"
        );
    }
}

#[tokio::test]
async fn a_choice_holding_a_comma_is_not_offered_where_several_are_picked() {
    let depots = CustomFilter::multi_select_from(
        "at",
        "Depot",
        |_| async {
            ["north", "head", "north,head"]
                .map(|d| (d.to_string(), d.to_string()))
                .to_vec()
        },
        |_| Condition::all(),
    );
    let app = app_with(vec![depots]).await;
    let (_, meta) = get(&app, "boss", "/admin/api/meta").await;
    let choices = meta["resources"][0]["filters"][0]["choices"]
        .as_array()
        .unwrap();
    let values: Vec<_> = choices.iter().map(|c| &c["value"]).collect();
    assert_eq!(values, ["north", "head"]);
}

#[tokio::test]
async fn a_comma_is_part_of_the_value_of_a_filter_that_takes_one() {
    let place = CustomFilter::text("place", "Place", |_| Condition::all());
    let app = app_with(vec![place, starts().shown_when("place", &["a"])]).await;
    let (status, list) = get(&app, "boss", &format!("{PARCELS}?f.place=a&f.starts=A")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let (status, body) = get(&app, "boss", &format!("{PARCELS}?f.place=a,b&f.starts=A")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
}

#[tokio::test]
async fn facets_count_without_what_waits_on_the_filter_left_out() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(parcels::Entity);
    ctx.db.execute(&table).await.unwrap();
    let resource = Resource::new::<parcels::Entity, parcels::ActiveModel>("parcels", "Parcels")
        .field(Field::text("name"))
        .field(
            Field::select("depot", &[("north", "North"), ("head", "Head office")])
                .filterable()
                .facets(),
        )
        .filter(starts().shown_when("depot", &["north"]))
        // Waits on the one that waits, so goes with it.
        .filter(
            CustomFilter::text("ends", "Ends with", |text| {
                Condition::all().add(parcels::Column::Name.ends_with(text))
            })
            .shown_when("starts", &["A"]),
        );
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true });
    let app = App {
        router: active_admin.mount(Router::new(), &ctx).unwrap(),
    };
    for (name, depot) in [("A", "north"), ("B", "head")] {
        app.boss_creates(PARCELS, json!({ "name": name, "depot": depot }))
            .await;
    }

    let url = format!("{PARCELS}/facets?f.depot=north&f.starts=A&f.ends=A");
    let (status, counts) = get(&app, "boss", &url).await;
    assert_eq!(status, StatusCode::OK, "{counts}");
    assert_eq!(counts["depot"], json!({ "north": 1, "head": 1 }));
    // What the list refuses, the counts refuse.
    let url = format!("{PARCELS}/facets?f.depot=head&f.starts=A");
    let (status, body) = get(&app, "boss", &url).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
}

#[tokio::test]
async fn a_wait_on_several_cannot_want_a_value_holding_a_comma() {
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource(vec![
            kind(),
            starts().shown_when("kind", &["a,b"]),
        ]));
    let error = active_admin
        .mount(Router::new(), &ctx)
        .unwrap_err()
        .to_string();
    assert!(error.contains("shown_when"), "{error}");
}
