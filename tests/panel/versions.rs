//! Versions of a record: kept, compared, gone back to.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Resource};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ActiveModelTrait, ColumnTrait, ConnectionTrait, DbBackend, Schema, Set};
use serde_json::{json, Value};

use crate::support::{
    admin_changes, categories_resource, context, item, products, products_resource, App, PRODUCTS,
};

mod admin_versions {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "admin_versions")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub resource: String,
        pub record_id: String,
        pub user_pid: String,
        pub snapshot: Json,
        #[sea_orm(default_expr = "Expr::current_timestamp()")]
        pub created_at: DateTimeUtc,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn kept(most: usize) -> Resource {
    // Viewers may look, and nothing else.
    products_resource()
        .versions(most)
        .authorize(|_, pid, action| async move { pid != "viewer" || action == Action::Read })
}

async fn app_with(resource: Resource) -> (App, AppContext) {
    let ctx = context().await;
    for table in [
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_versions::Entity),
        Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .versions::<admin_versions::Entity, admin_versions::ActiveModel>()
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

async fn made(app: &App, name: &str) -> String {
    let (code, row) = app
        .as_user("ann", "POST", PRODUCTS, Some(item(name, "draft")))
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    format!("{PRODUCTS}/{}", row["id"])
}

async fn rename(app: &App, record: &str, name: &str) {
    let (code, body) = app
        .as_user("ann", "PATCH", record, Some(json!({ "name": name })))
        .await;
    assert_eq!(code, StatusCode::OK, "{body}");
}

async fn listed(app: &App, user: &str, record: &str) -> Vec<Value> {
    let (code, versions) = app
        .as_user(user, "GET", &format!("{record}/versions"), None)
        .await;
    assert_eq!(code, StatusCode::OK, "{versions}");
    versions.as_array().unwrap().clone()
}

#[tokio::test]
async fn are_not_for_a_record_the_rule_keeps_from_them() {
    let resource = kept(10).authorize_record(|_, pid, action, record| async move {
        match pid.as_str() {
            "bob" => record["name"] != "two",
            "carol" => action == Action::Read,
            _ => true,
        }
    });
    let (app, _) = app_with(resource).await;
    let record = made(&app, "one").await;
    rename(&app, &record, "two").await;
    let versions = listed(&app, "ann", &record).await;
    let first = &versions[1]["id"];
    let list = format!("{record}/versions");
    let compare = format!("{list}/compare?from={first}");
    let restore = format!("{list}/{first}/restore");
    for (user, method, url) in [
        ("bob", "GET", &list),
        ("bob", "GET", &compare),
        ("carol", "POST", &restore),
    ] {
        let (code, refused) = app.as_user(user, method, url, None).await;
        assert_eq!(code, StatusCode::FORBIDDEN, "{user} {url}: {refused}");
    }
    assert_eq!(listed(&app, "carol", &record).await.len(), 2);
}

#[tokio::test]
async fn a_version_is_kept_for_each_save_that_changes_something() {
    let (app, _) = app_with(kept(10)).await;
    let record = made(&app, "one").await;
    rename(&app, &record, "two").await;
    // Saving what's there adds none.
    rename(&app, &record, "two").await;
    rename(&app, &record, "three").await;

    let versions = listed(&app, "ann", &record).await;
    assert_eq!(versions.len(), 3, "{versions:?}");
    assert_eq!(versions[0]["user"], "ann");
    assert!(versions[0]["at"].is_string());
    assert!(versions[0]["id"].as_i64() > versions[1]["id"].as_i64());
}

#[tokio::test]
async fn the_record_as_it_was_is_the_first_version_of_one_kept_before() {
    let (app, ctx) = app_with(kept(10)).await;
    // Saved before versions were kept: not through the panel.
    let old = products::ActiveModel {
        name: Set("old".into()),
        price: Set(5),
        status: Set("draft".into()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .unwrap();
    let record = format!("{PRODUCTS}/{}", old.id);
    assert!(listed(&app, "ann", &record).await.is_empty());
    rename(&app, &record, "new").await;

    let versions = listed(&app, "ann", &record).await;
    assert_eq!(versions.len(), 2, "{versions:?}");
    assert!(versions[1]["user"].is_null(), "{versions:?}");
    let (_, diff) = app
        .as_user(
            "ann",
            "GET",
            &format!(
                "{record}/versions/compare?from={}&to={}",
                versions[1]["id"], versions[0]["id"]
            ),
            None,
        )
        .await;
    assert_eq!(diff["changes"]["name"], json!(["old", "new"]), "{diff}");
}

#[tokio::test]
async fn two_versions_are_compared_and_one_with_the_record() {
    let (app, _) = app_with(kept(10)).await;
    let record = made(&app, "one").await;
    rename(&app, &record, "two").await;
    let versions = listed(&app, "ann", &record).await;
    let (first, second) = (&versions[1]["id"], &versions[0]["id"]);

    let compare = |query: String| {
        let (app, record) = (&app, &record);
        async move {
            app.as_user(
                "ann",
                "GET",
                &format!("{record}/versions/compare?{query}"),
                None,
            )
            .await
        }
    };
    let (code, diff) = compare(format!("from={first}&to={second}")).await;
    assert_eq!(code, StatusCode::OK, "{diff}");
    assert_eq!(diff["changes"]["name"], json!(["one", "two"]));
    // What didn't change isn't there.
    assert!(diff["changes"].get("price").is_none(), "{diff}");

    // Without `to`, the record as it is.
    rename(&app, &record, "three").await;
    let (_, now) = compare(format!("from={first}")).await;
    assert_eq!(now["changes"]["name"], json!(["one", "three"]), "{now}");
    let (_, same) = compare(format!("from={second}&to={second}")).await;
    assert_eq!(same["changes"], json!({}));
    let (code, _) = compare("from=9999".into()).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn going_back_is_a_save_of_its_own() {
    let (app, _) = app_with(kept(10)).await;
    let record = made(&app, "one").await;
    rename(&app, &record, "two").await;
    let first = listed(&app, "ann", &record).await[1]["id"].clone();

    let (code, row) = app
        .as_user(
            "bob",
            "POST",
            &format!("{record}/versions/{first}/restore"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK, "{row}");
    assert_eq!(row["name"], "one");

    let versions = listed(&app, "ann", &record).await;
    assert_eq!(versions.len(), 3, "{versions:?}");
    assert_eq!(versions[0]["user"], "bob");
    let (_, history) = app
        .as_user("ann", "GET", &format!("{record}/history"), None)
        .await;
    let history = history.to_string();
    assert!(history.contains("restore_version"), "{history}");
}

#[tokio::test]
async fn going_back_is_checked_as_any_save_is() {
    let resource = kept(10).validate(|product, errors| {
        if product["name"] == "forbidden" {
            errors.add("name", "That name is not allowed");
        }
    });
    let (app, ctx) = app_with(resource).await;
    let record = made(&app, "one").await;
    rename(&app, &record, "two").await;
    let first = listed(&app, "ann", &record).await[1]["id"].clone();
    // A version that wouldn't pass now.
    let id: i64 = record.rsplit('/').next().unwrap().parse().unwrap();
    ctx.db
        .execute_unprepared(&format!(
            "UPDATE admin_versions SET snapshot = '{{\"name\":\"forbidden\"}}' WHERE id = {first}"
        ))
        .await
        .unwrap();
    let (code, error) = app
        .as_user(
            "ann",
            "POST",
            &format!("{record}/versions/{first}/restore"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
    let (_, row) = app
        .as_user("ann", "GET", &format!("{PRODUCTS}/{id}"), None)
        .await;
    assert_eq!(row["name"], "two");
}

#[tokio::test]
async fn only_the_latest_are_kept() {
    let (app, _) = app_with(kept(3)).await;
    let record = made(&app, "v1").await;
    for name in ["v2", "v3", "v4", "v5"] {
        rename(&app, &record, name).await;
    }
    let versions = listed(&app, "ann", &record).await;
    assert_eq!(versions.len(), 3, "{versions:?}");
    let (_, now) = app
        .as_user(
            "ann",
            "GET",
            &format!("{record}/versions/compare?from={}", versions[2]["id"]),
            None,
        )
        .await;
    assert_eq!(now["changes"]["name"], json!(["v3", "v5"]));
}

#[tokio::test]
async fn is_for_those_who_may_reach_the_record() {
    let reach = kept(10).rows(|_, pid| async move {
        if pid == "limited" {
            sea_orm::Condition::all().add(products::Column::Name.eq("never"))
        } else {
            sea_orm::Condition::all()
        }
    });
    let (app, _) = app_with(reach).await;
    let record = made(&app, "one").await;
    rename(&app, &record, "two").await;
    let versions = listed(&app, "ann", &record).await;
    let first = versions[1]["id"].clone();

    // A viewer may look, not go back.
    assert_eq!(listed(&app, "viewer", &record).await.len(), 2);
    let (code, _) = app
        .as_user(
            "viewer",
            "POST",
            &format!("{record}/versions/{first}/restore"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    // Another record's, or one out of reach, isn't there.
    let (code, _) = app
        .as_user("limited", "GET", &format!("{record}/versions"), None)
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let other = made(&app, "other").await;
    let (code, _) = app
        .as_user(
            "ann",
            "POST",
            &format!("{other}/versions/{first}/restore"),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);

    let (_, meta) = app.as_user("ann", "GET", "/admin/api/meta", None).await;
    let flagged = |meta: &Value, name: &str| {
        meta["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == name)
            .unwrap()["versions"]
            .clone()
    };
    assert_eq!(flagged(&meta, "products"), true);
    assert!(flagged(&meta, "categories").is_null());
}

#[tokio::test]
async fn a_resource_that_keeps_none_has_none() {
    let (app, _) = app_with(products_resource()).await;
    let record = made(&app, "one").await;
    let (code, _) = app
        .as_user("ann", "GET", &format!("{record}/versions"), None)
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn refuses_what_would_not_work() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_versions::Entity);
    ctx.db.execute(&table).await.unwrap();
    let with = |resource: Resource, table: bool| {
        let active_admin = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(categories_resource());
        let active_admin = if table {
            active_admin.versions::<admin_versions::Entity, admin_versions::ActiveModel>()
        } else {
            active_admin
        };
        active_admin
            .mount(Router::new(), &ctx)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    assert!(with(kept(5), false).contains("needs `ActiveAdmin::versions`"));
    assert!(with(kept(0), true).contains("from 1 to"));
    assert!(with(kept(501), true).contains("from 1 to"));
    assert!(with(kept(5), true).is_empty());
}
