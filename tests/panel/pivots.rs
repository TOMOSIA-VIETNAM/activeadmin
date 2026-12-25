use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{
    categories, categories_resource, context, products_resource, App, CATEGORIES, PRODUCTS,
};

pub mod memberships {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "memberships")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub product_id: i64,
        #[sea_orm(primary_key, auto_increment = false)]
        pub category_id: i64,
        pub role: String,
        pub position: Option<i64>,
        pub private_note: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn relation() -> Field {
    Field::many_to_many::<memberships::Entity, memberships::ActiveModel>(
        "members",
        "categories",
        "name",
        ("product_id", "category_id"),
    )
}

pub fn active_admin() -> ActiveAdmin {
    let field = relation()
        .with_pivot_fields([
            Field::select("role", &[("member", "Member"), ("lead", "Lead")]),
            Field::number("position"),
        ])
        .choices_where(|_| async {
            Condition::all().add(categories::Column::Name.ne("Unavailable"))
        });
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(
            products_resource()
                .field(field)
                .authorize(
                    |_, pid, action| async move { pid != "reader" || action != Action::Update },
                ),
        )
        .resource(categories_resource().per_page(2).rows(|_, pid| async move {
            if pid == "reader" {
                Condition::all()
                    .add(categories::Column::Name.ne("Private"))
                    .into()
            } else {
                Rows::All
            }
        }))
        .authorize(|_, _| async { true })
}

#[tokio::test]
async fn links_store_attributes_and_page_through_only_visible_targets() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(memberships::Entity);
    ctx.db.execute(&table).await.unwrap();
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let (code, owner) = app
        .post(
            PRODUCTS,
            json!({"name":"Product","price":5,"status":"draft"}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{owner}");
    let path = format!("{PRODUCTS}/{}/many_to_many/members", owner["id"]);
    let opts = format!("{path}/options");
    let writes = format!("{path}/members");
    let mut categories = Vec::new();
    for name in ["Engineering", "Design", "Private", "Support", "Unavailable"] {
        let (code, target) = app.post(CATEGORIES, json!({"name":name})).await;
        assert_eq!(code, StatusCode::CREATED, "{target}");
        categories.push(target["id"].as_i64().unwrap());
    }
    assert_eq!(
        app.get(&format!("{opts}?q=Engine")).await.1,
        json!([{"id":categories[0],"label":"Engineering"}])
    );
    assert_eq!(app.get(&format!("{opts}?q=Unavailable")).await.1, json!([]));
    let (code, invalid) = app
        .post(
            &writes,
            json!({"id":categories[0].to_string(),"values":{"role":"unknown"}}),
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{invalid}");
    assert!(invalid["errors"]["role"].is_string());
    assert_eq!(app.get(&path).await.1["total"], 0);
    for (position, id) in categories.iter().take(4).enumerate() {
        let (code, row) = app.post(&writes, json!({"id":id.to_string(),"values":{"role":"member","position":position,"private_note":"ignored"}})).await;
        assert_eq!(code, StatusCode::NO_CONTENT, "{row}");
    }
    let (code, _) = app
        .post(
            &writes,
            json!({"id":categories[4].to_string(),"values":{"role":"member"}}),
        )
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    assert_eq!(app.get(&opts).await.1, json!([]));
    let (code, first) = app.get(&path).await;
    assert_eq!(code, StatusCode::OK, "{first}");
    assert_eq!(first["total"], 4);
    assert_eq!(first["total_pages"], 2);
    assert_eq!(first["rows"].as_array().unwrap().len(), 2);
    assert_eq!(first["editable"], true);
    let (_, second) = app.get(&format!("{path}?page=2")).await;
    assert_eq!(second["rows"][0]["id"], categories[1]);
    assert_eq!(
        second["rows"][0]["pivot"],
        json!({"role":"member","position":1})
    );
    let (code, limited) = app
        .send(
            "GET",
            &format!("{path}?q=Private"),
            Some("reader"),
            None,
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{limited}");
    assert_eq!(limited["editable"], false);
    assert_eq!(limited["total"], 0);
    let linked = format!("{writes}/{}", categories[1]);
    let (code, _) = app
        .send(
            "PATCH",
            &linked,
            Some("reader"),
            Some(json!({"role":"lead"})),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let (code, row) = app
        .patch(&linked, json!({"role":"lead","id":categories[0]}))
        .await;
    assert_eq!(code, StatusCode::NO_CONTENT, "{row}");
    let (_, searched) = app.get(&format!("{path}?q=Design")).await;
    assert_eq!(
        searched["rows"][0]["pivot"],
        json!({"role":"lead","position":1})
    );
    assert_eq!(app.delete(&linked).await.0, StatusCode::NO_CONTENT);
    assert_eq!(
        app.get(&format!("{CATEGORIES}/{}", categories[1])).await.0,
        StatusCode::OK
    );
    assert_eq!(app.get(&path).await.1["total"], 3);
    assert_eq!(
        app.get(&format!("{PRODUCTS}/{}", owner["id"])).await.1["members"],
        serde_json::Value::Null
    );
}

#[tokio::test]
async fn mount_refuses_wrong_pivot_declarations() {
    let ctx = context().await;
    for field in [
        Field::text("name").as_association_table(),
        relation().with_pivot_fields([Field::text("missing")]),
        relation().with_pivot_fields([Field::number("product_id")]),
        relation().with_pivot_fields([Field::external_image("role")]),
        relation().with_pivot_fields([Field::text("role"), Field::text("role")]),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource().field(field))
            .resource(categories_resource())
            .mount(Router::new(), &ctx);
        assert!(result.is_err());
    }
}

#[tokio::test]
async fn open_panels_are_told_when_a_link_is_made_and_broken() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(memberships::Entity);
    ctx.db.execute(&table).await.unwrap();
    let (realtime, announced) = crate::support::announcements();
    let router = active_admin()
        .realtime_with(realtime)
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let owner = app.product("Product", 5).await;
    let (_, target) = app.post(CATEGORIES, json!({"name":"Engineering"})).await;
    let members = format!("{PRODUCTS}/{owner}/many_to_many/members/members");
    announced.take();
    let link = json!({"id":target["id"].to_string(),"values":{"role":"member","position":1}});
    let (status, body) = app.post(&members, link).await;
    assert!(status.is_success(), "{body}");
    assert_eq!(announced.take(), [format!("products/{owner}")]);
    let (status, _) = app.delete(&format!("{members}/{}", target["id"])).await;
    assert!(status.is_success());
    assert_eq!(announced.take(), [format!("products/{owner}")]);
}
