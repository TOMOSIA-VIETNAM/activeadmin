use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, EntityTrait, Schema};
use serde_json::json;

use crate::support::{self, admin_changes, App, CATEGORIES, PRODUCTS};

pub mod notes {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "notes")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub subject_type: Option<String>,
        pub subject_id: Option<i64>,
    }

    #[derive(Clone, Copy, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}
    impl ActiveModelBehavior for ActiveModel {}
}

pub const NOTES: &str = "/admin/api/resources/notes";

pub fn resource() -> Resource {
    Resource::new::<notes::Entity, notes::ActiveModel>("notes", "Notes")
        .field(Field::text("name"))
        .field(Field::belongs_to_any(
            ("subject_type", "subject_id"),
            &[("categories", "name"), ("products", "name")],
        ))
        .exportable()
}

pub fn targets() -> [Resource; 2] {
    [
        support::categories_resource()
            .authorize(|_, pid, _| async move { pid != "restricted" })
            .rows(|_, pid| async move {
                if pid == "limited" {
                    Rows::None
                } else {
                    Rows::All
                }
            }),
        support::products_resource(),
    ]
}

#[tokio::test]
async fn a_reference_selects_by_type_checks_access_and_keeps_the_two_columns_together() {
    let ctx = support::context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(notes::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let [categories, products] = targets();
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(resource())
            .resource(categories)
            .resource(products)
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, category) = app.post(CATEGORIES, json!({"name":"Accessories"})).await;
    let (_, product) = app
        .post(
            PRODUCTS,
            json!({"name":"Laptop","price":20,"status":"draft"}),
        )
        .await;
    assert!(category["id"].is_number() && product["id"].is_number());
    let options = format!("{NOTES}/options/subject_id?type=categories&q=cess");
    let (code, choices) = app.get(&options).await;
    assert_eq!(code, StatusCode::OK, "{choices}");
    assert_eq!(
        choices,
        json!([{"id":category["id"],"label":"Accessories"}])
    );
    let (code, empty) = app.send("GET", &options, Some("limited"), None, None).await;
    assert_eq!(code, StatusCode::OK, "{empty}");
    assert_eq!(empty, json!([]));
    assert_eq!(
        app.send("GET", &options, Some("restricted"), None, None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    let category_reference = json!({"type":"categories","id":category["id"]});
    let product_reference = json!({"type":"products","id":product["id"]});
    let (code, note) = app
        .post(
            NOTES,
            json!({"name":"Note","subject_id":category_reference}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{note}");
    let id = note["id"].as_i64().unwrap();
    let url = format!("{NOTES}/{id}");
    let (_, shown) = app.get(&url).await;
    assert_eq!(shown["subject_id"], category_reference);
    assert_eq!(shown["_labels"]["subject_id"], "Accessories");
    assert!(shown.get("subject_type").is_none());

    for pid in ["restricted", "limited"] {
        let (_, row) = app.send("GET", &url, Some(pid), None, None).await;
        assert!(row["subject_id"].is_null() && row["_labels"]["subject_id"].is_null());
        let (code, _) = app
            .send(
                "PATCH",
                &url,
                Some(pid),
                Some(json!({"name":"Renamed"})),
                None,
            )
            .await;
        assert_eq!(code, StatusCode::OK);
    }
    for invalid in [
        json!({"type":"unknown","id":1}),
        json!({"type":"categories","id":99999}),
        json!({"type":"categories","id":""}),
    ] {
        let (code, error) = app
            .send(
                "PATCH",
                &url,
                Some("admin"),
                Some(json!({"subject_id":invalid})),
                Some("vi"),
            )
            .await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert!(error["errors"]["subject_id"]
            .as_str()
            .unwrap()
            .contains("bản ghi"));
    }

    let (code, note) = app
        .patch(&url, json!({"subject_id":product_reference}))
        .await;
    assert_eq!(code, StatusCode::OK, "{note}");
    assert_eq!(note["subject_id"], product_reference);
    let row = notes::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.subject_type.as_deref(), Some("products"));
    assert_eq!(row.subject_id, product["id"].as_i64());
    let (_, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(
        history[0]["changes"]["subject_id"],
        json!(["Accessories", "Laptop"])
    );
    let (_, history) = app
        .send(
            "GET",
            &format!("{url}/history"),
            Some("restricted"),
            None,
            None,
        )
        .await;
    assert_eq!(history[0]["changes"]["subject_id"], json!([null, "Laptop"]));
    let (_, csv) = support::page(&app, &format!("{NOTES}/export")).await;
    assert!(csv.contains("Laptop"), "{csv}");
    let (_, cleared) = app.patch(&url, json!({"subject_id":null})).await;
    assert!(cleared["subject_id"].is_null());
    let row = notes::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((row.subject_type, row.subject_id), (None, None));
}

#[tokio::test]
async fn mount_rejects_bad_columns_and_targets() {
    let ctx = support::context().await;
    for field in [
        Field::belongs_to_any(("name", "subject_id"), &[("products", "name")]),
        Field::belongs_to_any(("subject_type", "subject_id"), &[("missing", "name")]),
        Field::belongs_to_any(("subject_type", "subject_id"), &[("products", "price")]),
        Field::belongs_to_any(
            ("subject_type", "subject_id"),
            &[("products", "name"), ("products", "name")],
        ),
    ] {
        let owner =
            Resource::new::<notes::Entity, notes::ActiveModel>("notes", "Notes").field(field);
        let [categories, products] = targets();
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(owner)
            .resource(categories)
            .resource(products)
            .mount(Router::new(), &ctx);
        assert!(mounted.is_err(), "{mounted:?}");
    }
}
