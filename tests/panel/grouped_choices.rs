//! Choices listed under headings.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, names, App};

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
        pub city: Option<String>,
        pub town: Option<String>,
        pub extras: Option<Json>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn fields() -> Vec<Field> {
    let cities: &[(&str, &[(&str, &str)])] = &[
        ("North", &[("hn", "Hanoi"), ("hp", "Haiphong")]),
        ("South", &[("sg", "Saigon")]),
    ];
    // Out of order, with a blank heading and a repeat.
    let towns = Field::select_from_grouped("town", |choosing| {
        let boss = choosing.user_pid == "boss";
        async move {
            let mut all = vec![
                ("B", "b1", "Bee one"),
                ("A", "a1", "Ay one"),
                ("B", "b2", "Bee two"),
                ("", "c1", "Loose"),
                ("A", "a1", "Ay again"),
            ];
            if boss {
                all.push(("C", "c2", "Boss only"));
            }
            all.into_iter()
                .map(|(g, v, l)| (g.to_string(), v.to_string(), l.to_string()))
                .collect()
        }
    });
    let extras = Field::select_grouped(
        "extras",
        &[("Wrap", &[("gift", "Gift")]), ("Ship", &[("fast", "Fast")])],
    )
    .multiple();
    vec![
        Field::text("name"),
        Field::select_grouped("city", cities).filterable(),
        towns,
        extras,
    ]
}

async fn app() -> App {
    let ctx: AppContext = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(parcels::Entity);
    ctx.db.execute(&table).await.unwrap();
    let resource = fields()
        .into_iter()
        .fold(
            Resource::new::<parcels::Entity, parcels::ActiveModel>("parcels", "Parcels"),
            Resource::field,
        )
        .exportable();
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true });
    App {
        router: active_admin.mount(Router::new(), &ctx).unwrap(),
    }
}

async fn options(app: &App, user: &str, field: usize) -> Vec<(String, Option<String>)> {
    let (_, meta) = app.as_user(user, "GET", "/admin/api/meta", None).await;
    meta["resources"][0]["fields"][field]["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            let group = o["group"].as_str().map(str::to_string);
            (o["value"].as_str().unwrap().to_string(), group)
        })
        .collect()
}

#[tokio::test]
async fn a_select_lists_its_choices_under_headings() {
    let app = app().await;
    let found = options(&app, "ann", 1).await;
    let north = Some("North".to_string());
    assert_eq!(found[0], ("hn".to_string(), north.clone()));
    assert_eq!(found[1], ("hp".to_string(), north));
    assert_eq!(found[2], ("sg".to_string(), Some("South".to_string())));
}

#[tokio::test]
async fn choices_from_code_are_kept_together_under_their_headings() {
    let app = app().await;
    let found = options(&app, "ann", 2).await;
    let expected = [
        ("c1", None),
        ("b1", Some("B")),
        ("b2", Some("B")),
        ("a1", Some("A")),
    ];
    let found: Vec<_> = found
        .iter()
        .map(|(v, g)| (v.as_str(), g.as_deref()))
        .collect();
    assert_eq!(found, expected);
    // What only this user is offered, and what a blank heading means.
    assert_eq!(options(&app, "boss", 2).await.len(), 5);
}

#[tokio::test]
async fn only_the_choices_are_checked_not_the_headings() {
    let app = app().await;
    for (user, town, ok) in [
        ("ann", "b1", true),
        ("ann", "c2", false),
        ("boss", "c2", true),
    ] {
        let body = json!({ "name": "A", "city": "sg", "town": town, "extras": ["gift", "fast"] });
        let (status, reply) = app.as_user(user, "POST", PARCELS, Some(body)).await;
        let want = if ok {
            StatusCode::CREATED
        } else {
            StatusCode::UNPROCESSABLE_ENTITY
        };
        assert_eq!(status, want, "{user} {town}: {reply}");
    }
    for body in [
        json!({ "name": "B", "city": "North" }),
        json!({ "name": "B", "extras": ["Wrap"] }),
    ] {
        let (status, reply) = app.post(PARCELS, body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reply}");
    }
}

#[tokio::test]
async fn a_grouped_select_is_filtered_by_its_value() {
    let app = app().await;
    for (name, city) in [("A", "hn"), ("B", "sg")] {
        app.post(PARCELS, json!({ "name": name, "city": city }))
            .await;
    }
    let (status, list): (_, Value) = app.get(&format!("{PARCELS}?f.city=sg")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["B"]);
}

#[tokio::test]
async fn a_form_asking_again_gets_the_headings() {
    let app = app().await;
    let (status, found) = app.get(&format!("{PARCELS}/options/town")).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    assert_eq!(found[0], json!({ "id": "c1", "label": "Loose" }));
    assert_eq!(found[1]["group"], "B", "{found}");
}
