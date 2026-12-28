//! Tenants, roles, signing in as someone else, the second step and hidden ids,
//! all on one panel.

use activeadmin::Mount;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use activeadmin::{ActiveAdmin, Field, Resource, Sqids, Tenant};
use axum::{body::to_bytes, body::Body, http::Request, http::StatusCode, Router};
use loco_rs::{app::AppContext, auth::jwt::JWT};
use sea_orm::{ActiveModelTrait, ConnectionTrait, DbBackend, EntityTrait, Schema, Set};
use serde_json::{json, Value};
use tower::ServiceExt;

use crate::mfa::{admin_mfa, code};
use crate::roles::admin_roles;
use crate::support::{admin_changes, categories, context, products_resource, SECRET};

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

/// A user's one sign-in: its token, and the proof of the second step once given.
struct SignIn {
    token: String,
    proof: Option<String>,
}

impl SignIn {
    fn of(user: &str) -> Self {
        Self::lasting(user, 3600)
    }

    /// Sign-ins of different lifetimes have different tokens.
    fn lasting(user: &str, lifetime: u64) -> Self {
        let token = JWT::new(SECRET)
            .generate_token(lifetime, user.to_string(), serde_json::Map::new())
            .unwrap();
        Self { token, proof: None }
    }
}

struct Panel {
    router: Router,
    identity: AppContext,
    /// Takes `ann` out of the north.
    ann_left: Arc<AtomicBool>,
}

async fn role(ctx: &AppContext, name: &str, superadmin: bool, grant: Value, members: &[&str]) {
    admin_roles::ActiveModel {
        name: Set(name.into()),
        superadmin: Set(superadmin),
        permissions: Set(grant),
        members: Set(json!(members)),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await
    .unwrap();
}

/// A tenant's database, run by `superadmins`, where `clerks` may only read
/// products, without their price. `ann` and `lee` are in its users table.
async fn tenant(superadmins: &[&str], clerks: &[&str]) -> AppContext {
    let ctx = context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(admin_roles::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
        schema.create_table_from_entity(users::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    role(&ctx, "Owners", true, json!({}), superadmins).await;
    let reading = json!({ "products": { "actions": ["read"], "hidden": ["price"] } });
    role(&ctx, "Clerks", false, reading, clerks).await;
    for (pid, name) in [("ann", "Ann"), ("lee", "Lee")] {
        users::ActiveModel {
            pid: Set(pid.into()),
            name: Set(name.into()),
            ..Default::default()
        }
        .insert(&ctx.db)
        .await
        .unwrap();
    }
    ctx
}

/// Two shops. `kim` and `ann` are clerks in the north and superadmins in the
/// south. `boss`, `sue` and `kim` may enter the panel.
async fn panel() -> Panel {
    let identity = context().await;
    identity
        .db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_mfa::Entity))
        .await
        .unwrap();
    let north = tenant(&["boss", "sue"], &["kim", "ann"]).await;
    let south = tenant(&["boss", "sue", "kim", "ann"], &[]).await;
    let ann_left = Arc::new(AtomicBool::new(false));
    let left = ann_left.clone();
    let users = Resource::new::<users::Entity, users::ActiveModel>("users", "Users")
        .field(Field::text("pid"))
        .field(Field::text("name"))
        .impersonate(|_, _, _| async { true });
    let categories =
        Resource::new::<categories::Entity, categories::ActiveModel>("categories", "Categories")
            .field(Field::text("name").searchable());
    let router = ActiveAdmin::new("Shops")
        .open_by_default()
        .tenants(
            [
                Tenant::new("north", "North", activeadmin::context_of(&north)),
                Tenant::new("south", "South", activeadmin::context_of(&south)),
            ],
            move |_, pid| {
                let keys: Vec<String> = if pid == "ann" && left.load(Ordering::Relaxed) {
                    vec!["south".into()]
                } else {
                    vec!["north".into(), "south".into()]
                };
                async move { keys }
            },
        )
        .obfuscate_ids(Sqids::default())
        .resource(products_resource())
        .resource(categories)
        .resource(users)
        .roles::<admin_roles::Entity, admin_roles::ActiveModel>()
        .history::<admin_changes::Entity, admin_changes::ActiveModel>()
        .mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>()
        .authorize(|_, pid| async move { matches!(pid.as_str(), "boss" | "sue" | "kim") })
        .mount(Router::new(), &identity)
        .unwrap();
    Panel {
        router,
        identity,
        ann_left,
    }
}

impl Panel {
    async fn call(
        &self,
        who: &SignIn,
        method: &str,
        url: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(url)
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {}", who.token));
        if let Some(proof) = &who.proof {
            request = request.header("x-mfa-token", proof);
        }
        let body = body.map_or_else(Body::empty, |b| Body::from(b.to_string()));
        let response = self
            .router
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn get(&self, who: &SignIn, url: &str) -> (StatusCode, Value) {
        self.call(who, "GET", url, None).await
    }

    /// Turn the second step on for this user, and keep the proof.
    async fn turn_on(&self, who: &mut SignIn) {
        let (status, setup) = self.call(who, "POST", "/admin/api/mfa/setup", None).await;
        assert_eq!(status, StatusCode::OK, "{setup}");
        let right = code(setup["secret"].as_str().unwrap(), 0);
        let body = Some(json!({ "code": right }));
        let (status, done) = self.call(who, "POST", "/admin/api/mfa/enable", body).await;
        assert_eq!(status, StatusCode::OK, "{done}");
        who.proof = Some(done["token"].as_str().unwrap().to_string());
    }

    /// The hidden id of the user `pid` in this tenant.
    async fn user_id(&self, tenant: &str, pid: &str) -> String {
        let url = format!("{tenant}/resources/users");
        let (status, list) = self.get(&SignIn::of("sue"), &url).await;
        assert_eq!(status, StatusCode::OK, "{list}");
        let rows = list["rows"].as_array().unwrap();
        let user = rows.iter().find(|row| row["pid"] == pid).unwrap();
        user["id"].as_str().expect("a hidden id").to_string()
    }

    /// Sign `admin` in as `pid` in this tenant.
    async fn act_as(&self, admin: &SignIn, tenant: &str, pid: &str) -> SignIn {
        let id = self.user_id(tenant, pid).await;
        let url = format!("{tenant}/resources/users/{id}/impersonate");
        let (status, started) = self.call(admin, "POST", &url, None).await;
        assert_eq!(status, StatusCode::OK, "{started}");
        SignIn {
            token: started["token"].as_str().unwrap().to_string(),
            proof: None,
        }
    }

    /// A category and a product in it, named after the shop. Their hidden ids.
    /// The category is renamed once, so its history holds its name.
    async fn stock(&self, tenant: &str, shop: &str) -> (String, String) {
        let sue = SignIn::of("sue");
        let body = Some(json!({ "name": "New" }));
        let url = format!("{tenant}/resources/categories");
        let (status, category) = self.call(&sue, "POST", &url, body).await;
        assert_eq!(status, StatusCode::CREATED, "{category}");
        let id = |row: &Value| row["id"].as_str().expect("a hidden id").to_string();
        let body = Some(json!({ "name": format!("{shop} tools") }));
        let url = format!("{url}/{}", id(&category));
        let (status, renamed) = self.call(&sue, "PATCH", &url, body).await;
        assert_eq!(status, StatusCode::OK, "{renamed}");
        let body = json!({
            "name": format!("{shop} lamp"),
            "price": 7,
            "status": "draft",
            "category_id": category["id"],
        });
        let url = format!("{tenant}/resources/products");
        let (status, product) = self.call(&sue, "POST", &url, Some(body)).await;
        assert_eq!(status, StatusCode::CREATED, "{product}");
        (id(&category), id(&product))
    }

    /// Set one thing on a role of this tenant, through the roles page.
    async fn change_role(&self, tenant: &str, name: &str, key: &str, value: Value) {
        let sue = SignIn::of("sue");
        let (status, found) = self.get(&sue, &format!("{tenant}/roles")).await;
        assert_eq!(status, StatusCode::OK, "{found}");
        let roles = found["roles"].as_array().unwrap();
        let mut role = roles.iter().find(|r| r["name"] == name).unwrap().clone();
        role[key] = value;
        let url = format!("{tenant}/roles/{}", role["id"]);
        let (status, saved) = self.call(&sue, "PUT", &url, Some(role)).await;
        assert_eq!(status, StatusCode::OK, "{saved}");
    }
}

#[tokio::test]
async fn each_tenant_gives_a_user_only_its_own_rights_also_after_one_of_them_changes() {
    let panel = panel().await;
    panel.stock(NORTH, "North").await;
    panel.stock(SOUTH, "South").await;
    let kim = SignIn::of("kim");
    let url = |tenant: &str, path: &str| format!("{tenant}/{path}");
    for _ in 0..2 {
        let (status, north) = panel.get(&kim, &url(NORTH, "resources/products")).await;
        assert_eq!(status, StatusCode::OK, "{north}");
        assert_eq!(north["rows"][0]["name"], "North lamp", "{north}");
        assert!(north["rows"][0].get("price").is_none(), "{north}");
        let (status, south) = panel.get(&kim, &url(SOUTH, "resources/products")).await;
        assert_eq!(status, StatusCode::OK, "{south}");
        assert_eq!(south["rows"][0]["price"], 7, "{south}");
        for path in ["resources/categories", "resources/users", "roles"] {
            let (status, body) = panel.get(&kim, &url(NORTH, path)).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {body}");
            let (status, body) = panel.get(&kim, &url(SOUTH, path)).await;
            assert_eq!(status, StatusCode::OK, "{path}: {body}");
        }
    }

    let grant = json!({ "categories": { "actions": ["read"] } });
    panel
        .change_role(NORTH, "Clerks", "permissions", grant)
        .await;
    let (status, body) = panel.get(&kim, &url(NORTH, "resources/products")).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    let (status, body) = panel.get(&kim, &url(NORTH, "resources/categories")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, south) = panel.get(&kim, &url(SOUTH, "resources/products")).await;
    assert_eq!(status, StatusCode::OK, "{south}");
    assert_eq!(south["rows"][0]["price"], 7, "{south}");
}

#[tokio::test]
async fn a_role_that_may_not_read_a_resource_gets_nothing_of_it_in_that_tenant() {
    let panel = panel().await;
    let (north_category, north_product) = panel.stock(NORTH, "North").await;
    let (south_category, south_product) = panel.stock(SOUTH, "South").await;
    let kim = SignIn::of("kim");

    let products = format!("{NORTH}/resources/products");
    for url in [
        products.clone(),
        format!("{products}/{north_product}"),
        format!("{products}/{north_product}/history"),
        format!("{products}/options/category_id"),
        format!("{NORTH}/search?q=tools"),
    ] {
        let (status, body) = panel.get(&kim, &url).await;
        assert_eq!(status, StatusCode::OK, "{url}: {body}");
        assert!(!body.to_string().contains("North tools"), "{url}: {body}");
    }
    let (_, shown) = panel
        .get(&kim, &format!("{products}/{north_product}"))
        .await;
    assert!(shown["_labels"]["category_id"].is_null(), "{shown}");
    let url = format!("{products}/options/category_id");
    let (_, options) = panel.get(&kim, &url).await;
    assert_eq!(options, json!([]));
    let (_, found) = panel.get(&kim, &format!("{NORTH}/search?q=tools")).await;
    assert_eq!(found, json!([]));
    let url = format!("{NORTH}/resources/categories/{north_category}/history");
    let (status, history) = panel.get(&kim, &url).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{history}");

    let products = format!("{SOUTH}/resources/products");
    let (_, shown) = panel
        .get(&kim, &format!("{products}/{south_product}"))
        .await;
    assert_eq!(shown["_labels"]["category_id"], "South tools", "{shown}");
    let url = format!("{products}/options/category_id");
    let (_, options) = panel.get(&kim, &url).await;
    assert_eq!(options[0]["label"], "South tools", "{options}");
    let (_, found) = panel.get(&kim, &format!("{SOUTH}/search?q=tools")).await;
    assert_eq!(found[0]["results"][0]["title"], "South tools", "{found}");
    let url = format!("{SOUTH}/resources/categories/{south_category}/history");
    let (status, history) = panel.get(&kim, &url).await;
    assert_eq!(status, StatusCode::OK, "{history}");
    assert!(history.to_string().contains("South tools"), "{history}");
}

#[tokio::test]
async fn acting_as_a_user_has_their_rights_there_and_none_in_their_other_tenant() {
    let panel = panel().await;
    panel.stock(NORTH, "North").await;
    let mut boss = SignIn::of("boss");
    panel.turn_on(&mut boss).await;
    let ann = panel.act_as(&boss, NORTH, "ann").await;

    let (status, meta) = panel.get(&ann, &format!("{NORTH}/meta")).await;
    assert_eq!(status, StatusCode::OK, "{meta}");
    assert_eq!(meta["impersonating"]["pid"], "ann", "{meta}");
    assert_eq!(meta["roles"], false, "{meta}");
    let products = format!("{NORTH}/resources/products");
    let (status, list) = panel.get(&ann, &products).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["rows"][0]["name"], "North lamp", "{list}");
    assert!(list["rows"][0].get("price").is_none(), "{list}");
    let body = json!({ "name": "Mine", "price": 1, "status": "draft" });
    let (status, made) = panel.call(&ann, "POST", &products, Some(body)).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{made}");
    for path in ["resources/categories", "resources/users", "roles"] {
        let (status, body) = panel.get(&ann, &format!("{NORTH}/{path}")).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {body}");
    }
    let (_, own) = panel.get(&boss, &products).await;
    assert_eq!(own["rows"][0]["price"], 7, "{own}");

    // She is a superadmin in the south, which this sign-in doesn't reach.
    for path in ["meta", "resources/products", "roles"] {
        let (status, body) = panel.get(&ann, &format!("{SOUTH}/{path}")).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}: {body}");
    }

    panel
        .change_role(NORTH, "Clerks", "permissions", json!({}))
        .await;
    let (status, body) = panel.get(&ann, &products).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
}

#[tokio::test]
async fn only_the_admins_own_second_step_is_asked_to_act_as_someone() {
    let panel = panel().await;
    admin_mfa::ActiveModel {
        pid: Set("ann".into()),
        secret: Set("JBSWY3DPEHPK3PXP".into()),
        enabled: Set(true),
        recovery_codes: Set(json!([])),
        last_step: Set(None),
        ..Default::default()
    }
    .insert(&panel.identity.db)
    .await
    .unwrap();
    let mut boss = SignIn::of("boss");
    panel.turn_on(&mut boss).await;

    let id = panel.user_id(NORTH, "ann").await;
    let url = format!("{NORTH}/resources/users/{id}/impersonate");
    let unproven = SignIn::lasting("boss", 3601);
    let (status, body) = panel.call(&unproven, "POST", &url, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["mfa"], "verify", "{body}");

    let ann = panel.act_as(&boss, NORTH, "ann").await;
    let lee = panel.act_as(&boss, NORTH, "lee").await;
    let (status, list) = panel
        .get(&ann, &format!("{NORTH}/resources/products"))
        .await;
    assert_eq!(status, StatusCode::OK, "{list}");

    for who in [&ann, &lee] {
        for (path, body) in [
            ("setup", None),
            ("enable", Some(json!({ "code": "000000" }))),
            ("verify", Some(json!({ "code": "000000" }))),
            ("disable", Some(json!({ "code": "000000" }))),
        ] {
            let url = format!("/admin/api/mfa/{path}");
            let (status, answer) = panel.call(who, "POST", &url, body).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {answer}");
            assert!(answer.get("token").is_none(), "{path}: {answer}");
        }
    }
    let rows = admin_mfa::Entity::find()
        .all(&panel.identity.db)
        .await
        .unwrap();
    assert!(rows.iter().all(|row| row.pid != "lee"), "{rows:?}");
    let kept = rows.iter().find(|row| row.pid == "ann").unwrap();
    assert_eq!(kept.secret, "JBSWY3DPEHPK3PXP", "{kept:?}");
}

#[tokio::test]
async fn a_two_step_proof_is_no_use_to_another_user_in_any_tenant() {
    let panel = panel().await;
    let mut boss = SignIn::of("boss");
    panel.turn_on(&mut boss).await;
    let mut kim = SignIn::of("kim");
    panel.turn_on(&mut kim).await;
    let borrowed = SignIn {
        token: kim.token.clone(),
        proof: boss.proof.clone(),
    };
    let lent = SignIn {
        token: boss.token.clone(),
        proof: kim.proof.clone(),
    };
    for tenant in [NORTH, SOUTH] {
        let url = format!("{tenant}/resources/products");
        for who in [&boss, &kim] {
            let (status, body) = panel.get(who, &url).await;
            assert_eq!(status, StatusCode::OK, "{body}");
        }
        for who in [&borrowed, &lent] {
            let (status, body) = panel.get(who, &url).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
            assert_eq!(body["mfa"], "verify", "{body}");
        }
    }
}

#[tokio::test]
async fn hidden_ids_open_each_tenants_own_record_and_a_bare_number_opens_none() {
    let panel = panel().await;
    let (_, north_product) = panel.stock(NORTH, "North").await;
    let (_, south_product) = panel.stock(SOUTH, "South").await;
    // Both are the first record of their table.
    assert_eq!(north_product, south_product);
    let sue = SignIn::of("sue");
    let boss = SignIn::of("boss");
    for (tenant, shop) in [(NORTH, "North"), (SOUTH, "South")] {
        let products = format!("{tenant}/resources/products");
        let (_, list) = panel.get(&sue, &products).await;
        let id = list["rows"][0]["id"].as_str().expect("a hidden id");
        let (status, shown) = panel.get(&sue, &format!("{products}/{id}")).await;
        assert_eq!(status, StatusCode::OK, "{shown}");
        assert_eq!(shown["name"], format!("{shop} lamp"), "{shown}");
        let (status, body) = panel.get(&sue, &format!("{products}/1")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        let url = format!("{tenant}/resources/users/1/impersonate");
        let (status, body) = panel.call(&boss, "POST", &url, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    }

    let ann = panel.act_as(&boss, NORTH, "ann").await;
    let products = format!("{NORTH}/resources/products");
    let (status, shown) = panel
        .get(&ann, &format!("{products}/{north_product}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{shown}");
    assert_eq!(shown["name"], "North lamp", "{shown}");
    let (status, body) = panel.get(&ann, &format!("{products}/1")).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test]
async fn going_back_ends_that_sign_in_only_and_keeps_the_admins_proof() {
    let panel = panel().await;
    let mut boss = SignIn::of("boss");
    panel.turn_on(&mut boss).await;
    let north = panel.act_as(&boss, NORTH, "ann").await;
    let south = panel.act_as(&boss, SOUTH, "ann").await;

    let url = format!("{NORTH}/impersonate/stop");
    let (status, body) = panel.call(&north, "POST", &url, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = panel.get(&north, &format!("{NORTH}/meta")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    let (status, meta) = panel.get(&south, &format!("{SOUTH}/meta")).await;
    assert_eq!(status, StatusCode::OK, "{meta}");
    assert_eq!(meta["impersonating"]["pid"], "ann", "{meta}");
    for tenant in [NORTH, SOUTH] {
        let (status, meta) = panel.get(&boss, &format!("{tenant}/meta")).await;
        assert_eq!(status, StatusCode::OK, "{meta}");
        assert!(meta["impersonating"].is_null(), "{meta}");
    }
}

#[tokio::test]
async fn it_ends_when_the_admins_role_in_that_tenant_no_longer_reaches_the_users() {
    let panel = panel().await;
    let boss = SignIn::of("boss");
    let north = panel.act_as(&boss, NORTH, "ann").await;
    let south = panel.act_as(&boss, SOUTH, "ann").await;
    let (status, body) = panel.get(&north, &format!("{NORTH}/meta")).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    panel
        .change_role(NORTH, "Owners", "members", json!(["sue"]))
        .await;
    let (status, body) = panel.get(&north, &format!("{NORTH}/meta")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    let (status, body) = panel.get(&south, &format!("{SOUTH}/meta")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn it_ends_when_the_user_leaves_the_tenant() {
    let panel = panel().await;
    let boss = SignIn::of("boss");
    let ann = panel.act_as(&boss, NORTH, "ann").await;
    let products = format!("{NORTH}/resources/products");
    let (status, body) = panel.get(&ann, &products).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    panel.ann_left.store(true, Ordering::Relaxed);
    let (status, body) = panel.get(&ann, &products).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    let (status, body) = panel.get(&boss, &products).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}
