//! Fields side by side, labels above, and a sidebar.

use axum::Router;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;
use stationmaster::{Field, Resource, Station, Width};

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

fn station(resource: Resource) -> Station {
    Station::new("Test")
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
        router: station(resource).mount(Router::new(), &ctx).unwrap(),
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
    ] {
        let error = station(resource).mount(Router::new(), &ctx).unwrap_err();
        assert!(error.to_string().contains(why), "{why}: {error}");
    }
}
