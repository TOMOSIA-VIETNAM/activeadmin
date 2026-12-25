use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{self, accounts, admin_changes, App};

const BASE: &str = "/admin/api/resources/areas";

pub fn resource() -> Resource {
    Resource::new::<accounts::Entity, accounts::ActiveModel>("areas", "Areas")
        .field(Field::email("email"))
        .field(Field::password("password", |value| {
            Ok(format!("hash-{value}"))
        }))
        .field(Field::text("role").default("member"))
        .field(Field::area("settings").label("Boundary"))
        .exportable()
}

fn boundary() -> Value {
    json!({"type":"Polygon","coordinates":[[[0.0,0.0],[4.0,0.0],[4.0,4.0],[0.0,4.0],[0.0,0.0]],
        [[1.0,1.0],[1.0,2.0],[2.0,2.0],[2.0,1.0],[1.0,1.0]]]})
}

#[tokio::test]
async fn area_checks_polygon_topology_and_preserves_readable_history_and_csv() {
    let ctx = support::context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(accounts::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(resource())
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };

    let (code, row) = app
        .post(
            BASE,
            json!({
                "email":"one@example.test","password":"test","settings":boundary()
            }),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    assert_eq!(row["settings"], boundary());
    let url = format!("{BASE}/{}", row["id"]);
    let (_, list) = app.get(BASE).await;
    assert_eq!(list["rows"][0]["settings"], boundary());

    for (locale, invalid) in [
        (
            "en",
            json!({"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,1]]]}),
        ),
        (
            "vi",
            json!({"type":"Polygon","coordinates":[[[0,0],[181,0],[1,1],[0,0]]]}),
        ),
        (
            "en",
            json!({"type":"Polygon","coordinates":[[[0,0],[2,2],[0,2],[3,0],[0,0]]]}),
        ),
        (
            "vi",
            json!({"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,0]],[[5,5],[5,6],[6,6],[5,5]]]}),
        ),
    ] {
        let (code, error) = app
            .send(
                "PATCH",
                &url,
                Some("admin"),
                Some(json!({"settings":invalid})),
                Some(locale),
            )
            .await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert!(error["errors"]["settings"]
            .as_str()
            .unwrap()
            .contains("GeoJSON"));
    }

    let multi = json!({"type":"MultiPolygon","coordinates":[boundary()["coordinates"], [[[10.0,10.0],[12.0,10.0],[12.0,12.0],[10.0,10.0]]]]});
    let (code, changed) = app.patch(&url, json!({"settings":multi.to_string()})).await;
    assert_eq!(code, StatusCode::OK, "{changed}");
    assert_eq!(changed["settings"], multi);
    let (_, csv) = support::page(&app, &format!("{BASE}/export")).await;
    assert!(
        csv.contains("0 0, 4 0, 4 4") && csv.contains("10 10, 12 10, 12 12"),
        "{csv}"
    );
    let (_, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(
        history[0]["changes"]["settings"],
        json!([boundary(), multi])
    );
    assert_eq!(
        app.patch(&url, json!({"settings":null})).await.1["settings"],
        Value::Null
    );
}

#[tokio::test]
async fn mount_refuses_invalid_area_declarations() {
    let ctx = support::context().await;
    for field in [
        Field::area("email"),
        Field::area("missing"),
        Field::area("settings").sortable(),
        Field::area("settings").default(json!({"type":"Point","coordinates":[0,0]})),
        Field::area("settings").area_tiles("https://maps.example.test/{z}/{x}.png", "Map"),
        Field::email("email").area_tiles("https://maps.example.test/{z}/{x}/{y}.png", "Map"),
    ] {
        let resource =
            Resource::new::<accounts::Entity, accounts::ActiveModel>("areas", "Areas").field(field);
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(mounted.is_err(), "{mounted:?}");
    }
}
