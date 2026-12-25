//! Fields side by side, labels above, and a sidebar.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, FieldCard, Panel, Resource, Sidebar, Tab, Width};
use axum::Router;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{context, App};

mod gadgets {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "gadgets")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub first: Option<String>,
        pub last: Option<String>,
        pub status: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn active_admin(resource: Resource) -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .authorize(|_, _| async { true })
}

fn gadgets() -> Resource {
    Resource::new::<gadgets::Entity, gadgets::ActiveModel>("gadgets", "Gadgets")
}

#[tokio::test]
async fn the_interface_is_told_each_width_and_the_sidebar() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(gadgets::Entity);
    ctx.db.execute(&table).await.unwrap();
    let resource = gadgets()
        .field(Field::text("name").stacked())
        .field(Field::text("first").width(Width::Half))
        .field(Field::text("last").width(Width::Third))
        .sidebar([Field::text("status")]);
    let app = App {
        router: active_admin(resource).mount(Router::new(), &ctx).unwrap(),
    };
    let meta = app.get("/admin/api/meta").await.1;
    let resource = &meta["resources"][0];
    let fields = &resource["fields"];
    assert_eq!(fields[0]["stacked"], true);
    assert_eq!(fields[0]["width"], serde_json::Value::Null);
    assert_eq!(fields[1]["width"], "half");
    assert_eq!(fields[2]["width"], "third");
    assert_eq!(fields[3]["section"], 0);
    assert_eq!(
        resource["sections"],
        json!([{ "label": "", "tab": false, "side": true }])
    );
}

#[tokio::test]
async fn cards_the_heading_and_the_sidebar_go_where_they_are_declared() {
    let ctx = context().await;
    let resource =
        gadgets()
            .field_card(
                FieldCard::new("Standing")
                    .description("Where it is now")
                    .fields([Field::text("status")]),
            )
            .page_header()
            .panel_with(
                Panel::new("Names")
                    .fields([Field::text("name")])
                    .card(FieldCard::new("").fields([Field::text("first")])),
            )
            .sidebar_with(Sidebar::new().title("More").start().card(
                FieldCard::new("Secret title").fields([
                    Field::text("last").visible_if(|_, pid| async move { pid == "admin" }),
                ]),
            ));
    let app = App {
        router: active_admin(resource).mount(Router::new(), &ctx).unwrap(),
    };
    let meta = app.get("/admin/api/meta").await.1;
    let resource = &meta["resources"][0];
    let places: Vec<_> = resource["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| json!([f["key"], f["section"], f["card"]]))
        .collect();
    assert_eq!(
        json!(places),
        json!([
            ["status", 0, 0],
            ["name", 1, null],
            ["first", 1, 1],
            ["last", 2, 2]
        ])
    );
    assert_eq!(resource["header_after"], 1);
    assert_eq!(
        resource["sections"][2],
        json!({ "label": "More", "tab": false, "side": true, "start": true })
    );
    assert_eq!(
        resource["field_cards"],
        json!([
            { "label": "Standing", "description": "Where it is now" },
            { "label": "", "description": null },
            { "label": "Secret title", "description": null },
        ])
    );
    let (_, meta) = app.staff("GET", "/admin/api/meta", None).await;
    assert_eq!(
        meta["resources"][0]["field_cards"][2],
        serde_json::Value::Null,
        "a card's title goes with its fields"
    );
}

#[tokio::test]
async fn labels_go_above_across_the_app_but_for_fields_that_say_otherwise() {
    let ctx = context().await;
    let resource = gadgets()
        .field(Field::text("name"))
        .field(Field::text("first").label_beside());
    let app = App {
        router: active_admin(resource)
            .stacked_fields()
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let meta = app.get("/admin/api/meta").await.1;
    let fields = &meta["resources"][0]["fields"];
    assert_eq!(fields[0]["stacked"], true);
    assert_eq!(fields[1]["stacked"], false);
}

#[tokio::test]
async fn refuses_a_layout_that_cannot_work() {
    let ctx = context().await;
    for (resource, why) in [
        (
            gadgets()
                .sidebar([Field::text("name")])
                .sidebar([Field::text("first")]),
            "more than one `sidebar`",
        ),
        (
            gadgets().sidebar([Field::text("name").width(Width::Half)]),
            "can't have a `width`",
        ),
        (
            gadgets().field(Field::text("name").width(Width::Half).label_beside()),
            "no room for `label_beside`",
        ),
        (
            gadgets().sidebar([Field::text("name").label_beside()]),
            "no room for `label_beside`",
        ),
        (
            gadgets().tab_with(
                Tab::new("Names")
                    .fields([Field::text("name")])
                    .card(FieldCard::new("Empty")),
            ),
            "field card `Empty` needs at least one field",
        ),
        (
            gadgets().field(Field::text("name")).page_header(),
            "`page_header` goes after at least one panel",
        ),
        (
            gadgets().tab("Names", [Field::text("name")]).page_header(),
            "`page_header` goes after at least one panel",
        ),
        (
            gadgets()
                .panel("Names", [Field::text("name")])
                .page_header()
                .page_header(),
            "more than one `page_header`",
        ),
    ] {
        let error = active_admin(resource)
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains(why), "{why}: {error}");
    }
}
