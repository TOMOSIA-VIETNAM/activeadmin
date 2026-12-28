//! What one tenant decides stays in that tenant.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource, Tenant};
use axum::{body::to_bytes, body::Body, http::Request, http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ActiveModelTrait, ConnectionTrait, DbBackend, Schema, Set};
use serde_json::{json, Value};
use tower::ServiceExt;

use crate::roles::admin_roles;
use crate::support::{categories_resource, context, products_resource, App};

mod users {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "users")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub pid: String,
        pub name: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const NORTH: &str = "/admin/api/tenants/north";
const SOUTH: &str = "/admin/api/tenants/south";

/// A tenant's database, with the people in `superadmins` in charge of it.
async fn tenant(superadmins: &[&str]) -> AppContext {
    let ctx = context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(admin_roles::Entity),
        schema.create_table_from_entity(users::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    if !superadmins.is_empty() {
        admin_roles::ActiveModel {
            name: Set("Owners".into()),
            superadmin: Set(true),
            permissions: Set(json!({})),
            members: Set(json!(superadmins)),
            ..Default::default()
        }
        .insert(&ctx.db)
        .await
        .unwrap();
    }
    users::ActiveModel {
        pid: Set("ann".into()),
        name: Set("Ann".into()),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .unwrap();
    ctx
}

/// `boss` is in the north only, `ann` in both.
fn members(pid: &str) -> Vec<String> {
    match pid {
        "boss" => vec!["north".into()],
        "ann" | "sue" => vec!["north".into(), "south".into()],
        _ => Vec::new(),
    }
}

async fn with_roles(north: &[&str], south: &[&str]) -> App {
    let router = ActiveAdmin::new("Shops")
        .open_by_default()
        .tenants(
            [
                Tenant::new(
                    "north",
                    "North",
                    activeadmin::context_of(&tenant(north).await),
                ),
                Tenant::new(
                    "south",
                    "South",
                    activeadmin::context_of(&tenant(south).await),
                ),
            ],
            |_, pid| async move { members(&pid) },
        )
        .resource(products_resource())
        .resource(categories_resource())
        .roles::<admin_roles::Entity, admin_roles::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &context().await)
        .unwrap();
    App { router }
}

#[tokio::test]
async fn a_tenant_with_no_superadmin_yet_opens_no_other_tenant() {
    let app = with_roles(&[], &["sue"]).await;
    let roles = format!("{SOUTH}/roles");
    // Nobody runs the north yet, so everyone does; this fills any cache.
    let (status, _) = app
        .as_user("ann", "GET", &format!("{NORTH}/roles"), None)
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, seen) = app.as_user("ann", "GET", &roles, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{seen}");
    let grab = json!({ "name": "Mine", "superadmin": true, "members": ["ann"] });
    let (status, made) = app.as_user("ann", "POST", &roles, Some(grab)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{made}");
    let (status, rows) = app
        .as_user("ann", "GET", &format!("{SOUTH}/resources/products"), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{rows}");
}

#[tokio::test]
async fn a_change_to_one_tenants_roles_is_seen_there_at_once() {
    let app = with_roles(&["sue"], &["sue"]).await;
    let products = |root: &str| format!("{root}/resources/products");
    for root in [NORTH, SOUTH] {
        let (status, _) = app.as_user("ann", "GET", &products(root), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let reader = json!({
        "name": "Readers",
        "permissions": { "products": { "actions": ["read"] } },
        "members": ["ann"],
    });
    let (status, made) = app
        .as_user("sue", "POST", &format!("{NORTH}/roles"), Some(reader))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let (status, _) = app.as_user("ann", "GET", &products(NORTH), None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = app.as_user("ann", "GET", &products(SOUTH), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

fn users_resource() -> Resource {
    Resource::new::<users::Entity, users::ActiveModel>("users", "Users")
        .field(Field::text("pid"))
        .field(Field::text("name"))
        .impersonate(|_, _, _| async { true })
}

async fn as_token(app: &App, token: &str, method: &str, url: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(url)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn signing_in_as_someone_reaches_only_the_tenant_it_began_in() {
    let router = ActiveAdmin::new("Shops")
        .open_by_default()
        .tenants(
            [
                Tenant::new(
                    "north",
                    "North",
                    activeadmin::context_of(&tenant(&[]).await),
                ),
                Tenant::new(
                    "south",
                    "South",
                    activeadmin::context_of(&tenant(&[]).await),
                ),
            ],
            |_, pid| async move { members(&pid) },
        )
        .resource(products_resource())
        .resource(categories_resource())
        .resource(users_resource())
        .authorize(|_, pid| async move { pid == "boss" })
        .mount(Router::new(), &context().await)
        .unwrap();
    let app = App { router };
    let south = format!("{SOUTH}/resources/products");
    // The admin isn't in the south at all.
    let (status, _) = app.as_user("boss", "GET", &south, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, started) = app
        .as_user(
            "boss",
            "POST",
            &format!("{NORTH}/resources/users/1/impersonate"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let token = started["token"].as_str().unwrap();
    let north = format!("{NORTH}/resources/products");
    assert_eq!(as_token(&app, token, "GET", &north).await.0, StatusCode::OK);

    let (status, rows) = as_token(&app, token, "GET", &south).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{rows}");
    // The panel asks this first to know where it may go.
    let (status, found) = as_token(&app, token, "GET", "/admin/api/tenants").await;
    assert_eq!(status, StatusCode::OK, "{found}");
    assert_eq!(
        found["tenants"],
        json!([{ "key": "north", "label": "North" }])
    );
}
