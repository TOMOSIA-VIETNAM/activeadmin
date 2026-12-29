use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Discover, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{self, accounts, products, App};

pub fn resource() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .discover(Discover::all().except(&["description", "category_id"]))
        .field(Field::text("name").label("Product name"))
        .exportable()
}

#[tokio::test]
async fn discovery_merges_with_manual_fields_and_uses_the_normal_write_path() {
    let app = support::app_with(resource()).await;
    let (code, meta) = app.get("/admin/api/meta").await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    let fields = meta["resources"][0]["fields"].as_array().unwrap();
    let keys: Vec<_> = fields
        .iter()
        .map(|field| field["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["name", "price", "status", "created_at"]);
    assert_eq!(fields[0]["label"], "Product name");
    assert_eq!(fields[1]["kind"], "number");
    assert_eq!(fields[1]["required"], true);
    assert_eq!(fields[3]["readonly"], true);
    let base = "/admin/api/resources/products";
    let (code, invalid) = app
        .post(
            base,
            json!({"name":"Product","price":"bad","status":"ready"}),
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{invalid}");
    assert!(invalid["errors"]["price"].is_string());
    let (code, row) = app
        .post(
            base,
            json!({"name":"Product","price":21,"status":"ready","description":"ignored"}),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    assert_eq!(row["price"], 21);
    assert!(row.get("description").is_none());
    let (code, csv) = support::page(&app, &format!("{base}/export")).await;
    assert_eq!(code, StatusCode::OK, "{csv}");
    assert!(csv.contains("Product name") && !csv.contains("Description"));
}

#[tokio::test]
async fn discovery_applies_only_and_keeps_credential_columns_private() {
    let ctx = support::context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(accounts::Entity);
    ctx.db.execute(&table).await.unwrap();
    let resource = Resource::new::<accounts::Entity, accounts::ActiveModel>("accounts", "Accounts")
        .discover(Discover::all().only(&["email", "password", "settings"]));
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    let fields = meta["resources"][0]["fields"].as_array().unwrap();
    let keys: Vec<_> = fields
        .iter()
        .map(|field| field["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["email", "settings"]);
    assert_eq!(fields[0]["kind"], "email");
    assert_eq!(fields[1]["kind"], "json");
}

#[tokio::test]
async fn mount_rejects_invalid_discovery_lists() {
    let ctx = support::context().await;
    for discovery in [
        Discover::all().only(&["missing"]),
        Discover::all().except(&["name", "name"]),
    ] {
        let resource =
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .discover(discovery);
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(mounted.is_err(), "{mounted:?}");
    }
}

/// Tables of one name in two schemas, one with columns that hold secrets.
macro_rules! documents {
    ($module:ident, $schema:literal) => {
        mod $module {
            use sea_orm::entity::prelude::*;

            #[derive(
                Clone, Debug, PartialEq, DeriveEntityModel, serde::Serialize, serde::Deserialize,
            )]
            #[sea_orm(schema_name = $schema, table_name = "documents")]
            pub struct Model {
                #[sea_orm(primary_key)]
                pub id: i64,
                pub title: String,
                pub salt: String,
                pub pwd_hash: String,
                pub access_key: String,
                pub otp_seed: String,
                pub attachment: String,
            }

            #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
            pub enum Relation {}

            impl ActiveModelBehavior for ActiveModel {}
        }
    };
}
documents!(current, "public");
documents!(archive, "archive");

#[tokio::test]
async fn discovery_leaves_out_columns_whose_names_say_secret() {
    let ctx = support::context().await;
    let resource = Resource::new::<current::Entity, current::ActiveModel>("documents", "Documents")
        .discover(Discover::all());
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    let keys: Vec<_> = meta["resources"][0]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|field| field["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["title", "attachment"]);
}

#[tokio::test]
async fn one_table_name_in_two_schemas_cannot_share_files() {
    let ctx = support::context().await;
    let resources = |field: Field| {
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                Resource::new::<current::Entity, current::ActiveModel>("documents", "Documents")
                    .field(field),
            )
            .resource(
                Resource::new::<archive::Entity, archive::ActiveModel>("archive", "Archive")
                    .field(Field::text("title")),
            )
            .mount(Router::new(), &ctx)
    };
    let error = resources(Field::file("attachment"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("different schemas"), "{error}");
    // With nothing filed under the name, they may share it.
    let _router = resources(Field::text("title")).unwrap();
}
