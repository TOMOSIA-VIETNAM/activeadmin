//! The developer tools: who gets them, what they mask and what they list.

use activeadmin::Mount;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use activeadmin::{
    ActiveAdmin, CustomAction, CustomRepo, Field, Id, Resource, Rows, SourceColumn, SourcePage,
    SourceQuery, Sqids,
};
use axum::{body::to_bytes, body::Body, http::Request, http::StatusCode, Router};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ColumnType, Condition, ConnectionTrait, DbBackend, EntityTrait,
    Schema, Set,
};
use serde_json::{json, Value};
use tower::ServiceExt;

use crate::support::{categories_with_products, context, item, products_resource, App, CATEGORIES};

mod vaults {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "vaults")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub pw: String,
        pub flag: String,
        pub cost: i64,
        pub note: String,
        pub private_ref: String,
        pub extra: String,
        pub memo: Option<String>,
        pub settings: Option<Json>,
        pub reset_token: Option<String>,
        pub token_count: i64,
        pub serial: i64,
        pub owner: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod users {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "users")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub pid: String,
        pub api_key: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const RAW: &str = "/admin/api/resources/vaults/1/raw";
const COLUMNS: &str = "/admin/api/developer/columns";
const REFERENCE: &str = "/admin/api/developer/reference";
const META: &str = "/admin/api/meta";

/// What `dev` must never be sent.
const SECRETS: [&str; 11] = [
    "PW-SECRET",
    "FLAG-SECRET",
    "4242424",
    "NOTE-SECRET",
    "REF-SECRET",
    "EXTRA-SECRET",
    "MEMO-SECRET",
    "ACC-SECRET",
    "KEY-SECRET",
    "CS-SECRET",
    "TOKEN-SECRET",
];

fn vault(name: &str, label: &str) -> Resource {
    Resource::new::<vaults::Entity, vaults::ActiveModel>(name, label)
}

fn hashed(key: &str) -> Field {
    Field::password(key, |plain| Ok(plain.to_string()))
}

fn vaults_resource() -> Resource {
    let count = CustomAction::new("audit", "Audit", |_, _| async {
        Ok::<_, String>("Done".to_string())
    })
    .allowed_if(|_, pid| async move { pid == "boss" });
    vault("vaults", "Vaults")
        .field(Field::text("name").searchable().sortable())
        .field(hashed("pw"))
        .field(Field::hidden("flag"))
        .field(Field::number("cost").visible_if(|_, pid| async move { pid == "boss" }))
        .field(Field::number("cost_badge").for_column("cost"))
        .field(
            Field::computed("owner", |_| "worked out".into())
                .visible_if(|_, pid| async move { pid == "boss" }),
        )
        .field(Field::json("settings"))
        // A second call adds to the first.
        .mask_columns(&["memo"])
        .mask_columns(&["settings.account"])
        .unmask_columns(&["token_count", "settings.token_ttl"])
        .action(count)
        .rows(|_, pid| async move {
            if pid == "boss" {
                Rows::All
            } else {
                Rows::Where(Condition::all().add(vaults::Column::Owner.eq("dev")))
            }
        })
}

fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(vaults_resource())
        // The same table: a password, and a field nobody here may see.
        .resource(
            vault("vault_audits", "Audits")
                .field(Field::text("name"))
                .field(hashed("note"))
                .field(Field::text("private_ref").visible_if(|_, _| async { false })),
        )
        // And one nobody may read.
        .resource(
            vault("vault_archive", "Archive")
                .field(Field::text("extra"))
                .authorize(|_, _, _| async { false }),
        )
        .authorize(|_, pid| async move { matches!(pid.as_str(), "dev" | "boss" | "admin") })
}

fn for_developers(active_admin: ActiveAdmin) -> ActiveAdmin {
    active_admin.developer_tools(|_, pid| async move { matches!(pid.as_str(), "dev" | "boss") })
}

async fn mounted(active_admin: ActiveAdmin) -> App {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(vaults::Entity))
        .await
        .unwrap();
    for (name, owner) in [("Alpha", "dev"), ("Beta", "other")] {
        vaults::ActiveModel {
            name: Set(name.into()),
            pw: Set("PW-SECRET".into()),
            flag: Set("FLAG-SECRET".into()),
            cost: Set(4_242_424),
            note: Set("NOTE-SECRET".into()),
            private_ref: Set("REF-SECRET".into()),
            extra: Set("EXTRA-SECRET".into()),
            memo: Set(Some("MEMO-SECRET".into())),
            settings: Set(Some(json!({
                "account": "ACC-SECRET",
                "apiKey": "KEY-SECRET",
                "inner": [{ "Client-Secret": "CS-SECRET" }],
                "theme": "dark",
                "token_ttl": 60,
            }))),
            reset_token: Set(Some("TOKEN-SECRET".repeat(500))),
            token_count: Set(7),
            serial: Set(9_007_199_254_740_993),
            owner: Set(owner.into()),
            ..Default::default()
        }
        .insert(&ctx.db)
        .await
        .unwrap();
    }
    App {
        router: active_admin.mount(Router::new(), &ctx).unwrap(),
    }
}

/// The record the Raw tab shows `pid`: the whole answer, and the JSON in it.
async fn raw(app: &App, pid: &str, url: &str) -> (Value, Value) {
    let (status, answer) = app.as_user(pid, "GET", url, None).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let record = serde_json::from_str(answer["json"].as_str().unwrap()).unwrap();
    (answer, record)
}

fn found<'a>(list: &'a Value, key: &str, wanted: &str) -> Option<&'a Value> {
    list.as_array()
        .unwrap()
        .iter()
        .find(|item| item[key] == wanted)
}

#[tokio::test]
async fn off_unless_declared() {
    let app = mounted(active_admin()).await;
    for url in [RAW, COLUMNS, REFERENCE] {
        let (status, body) = app.as_user("dev", "GET", url, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{url} {body}");
    }
    let (_, meta) = app.as_user("dev", "GET", META, None).await;
    assert!(meta.get("developer_tools").is_none());
    assert!(found(&meta["resources"], "name", "vaults").unwrap()["raw"].is_null());
}

#[tokio::test]
async fn only_for_whom_the_rule_says_and_asked_each_time() {
    let on = Arc::new(AtomicBool::new(true));
    let rule = Arc::clone(&on);
    let app = mounted(active_admin().developer_tools(move |_, pid| {
        let on = Arc::clone(&rule);
        async move { pid == "dev" && on.load(Ordering::SeqCst) }
    }))
    .await;

    let (_, meta) = app.as_user("dev", "GET", META, None).await;
    assert_eq!(meta["developer_tools"], true);
    assert_eq!(
        found(&meta["resources"], "name", "vaults").unwrap()["raw"],
        true
    );
    let (_, meta) = app.as_user("admin", "GET", META, None).await;
    assert!(meta.get("developer_tools").is_none());
    for url in [RAW, COLUMNS, REFERENCE] {
        let (status, headers, _) = app.raw("GET", url, "dev", Vec::new()).await;
        assert_eq!(status, StatusCode::OK, "{url}");
        assert_eq!(headers["cache-control"], "private, no-store", "{url}");
        let status = app.as_user("admin", "GET", url, None).await.0;
        assert_eq!(status, StatusCode::NOT_FOUND, "{url}");
        let status = app.as_user("stranger", "GET", url, None).await.0;
        assert_eq!(status, StatusCode::FORBIDDEN, "{url}");
        let status = app.send("GET", url, None, None, None).await.0;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{url}");
    }

    on.store(false, Ordering::SeqCst);
    let status = app.as_user("dev", "GET", RAW, None).await.0;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn masks_whatever_may_be_secret() {
    let app = mounted(for_developers(active_admin())).await;
    let (answer, record) = raw(&app, "dev", RAW).await;
    let whole = answer.to_string();
    for secret in SECRETS {
        assert!(!whole.contains(secret), "{secret}: {whole}");
    }
    for column in [
        "pw",
        "flag",
        "cost",
        "note",
        "private_ref",
        "extra",
        "memo",
        "reset_token",
        "owner",
    ] {
        assert_eq!(record[column], "[masked]", "{column}");
    }
    assert_eq!(record["settings"]["account"], "[masked]");
    assert_eq!(record["settings"]["apiKey"], "[masked]");
    assert_eq!(record["settings"]["inner"][0]["Client-Secret"], "[masked]");
    assert_eq!(record["settings"]["theme"], "dark");
    assert_eq!(record["settings"]["token_ttl"], 60);
    assert_eq!(record["token_count"], 7);
    assert_eq!(record["name"], "Alpha");
    assert!(found_name(&answer["masked"], "settings.apiKey"));
    // Digits a browser would round are kept, in the table's order.
    let text = answer["json"].as_str().unwrap();
    assert!(text.contains("\"serial\": 9007199254740993"), "{text}");
    assert!(text.starts_with("{\n  \"id\": 1,\n  \"name\""), "{text}");

    // Who may see a field sees its column.
    let (_, record) = raw(&app, "boss", RAW).await;
    assert_eq!(record["cost"], 4_242_424);
    assert_eq!(record["pw"], "[masked]");
    assert_eq!(record["extra"], "[masked]");
}

fn found_name(list: &Value, name: &str) -> bool {
    list.as_array().unwrap().iter().any(|item| item == name)
}

#[tokio::test]
async fn opens_no_record_the_user_could_not_read() {
    let typed = vault("devs", "Devs")
        .field(Field::text("name"))
        .discriminator("owner", "dev");
    let app = mounted(for_developers(active_admin().resource(typed))).await;

    let other = "/admin/api/resources/vaults/2/raw";
    let status = app.as_user("dev", "GET", other, None).await.0;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(raw(&app, "boss", other).await.1["name"], "Beta");

    let status = app
        .as_user("boss", "GET", "/admin/api/resources/devs/2/raw", None)
        .await
        .0;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let archive = "/admin/api/resources/vault_archive/1/raw";
    let status = app.as_user("dev", "GET", archive, None).await.0;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let missing = "/admin/api/resources/vaults/99/raw";
    let status = app.as_user("dev", "GET", missing, None).await.0;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn lists_the_columns_no_field_declares() {
    let app = mounted(for_developers(active_admin())).await;
    let (status, answer) = app.as_user("dev", "GET", COLUMNS, None).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    for secret in SECRETS {
        assert!(!answer.to_string().contains(secret), "{secret}");
    }
    let table = found(&answer["tables"], "table", "vaults").unwrap();
    assert!(found(&table["resources"], "key", "vault_archive").is_none());
    let column = |name: &str| found(&table["columns"], "name", name).unwrap().clone();

    assert_eq!(column("id")["managed"], "id");
    assert_eq!(column("name")["covered"], true);
    assert_eq!(column("name")["type"], "string");
    assert_eq!(column("memo")["nullable"], true);
    // Covered, by fields this user can't be told of.
    for name in ["cost", "private_ref", "extra"] {
        assert_eq!(column(name)["covered"], true, "{name}");
        assert_eq!(column(name)["fields"], json!([]), "{name}");
        assert_eq!(column(name)["masked"], true, "{name}");
    }
    for name in ["memo", "reset_token"] {
        assert_eq!(column(name)["covered"], false, "{name}");
        assert_eq!(column(name)["note"], "secret", "{name}");
        assert!(column(name)["line"].is_null(), "{name}");
    }
    assert_eq!(
        column("serial")["line"],
        ".field(Field::number(\"serial\").sortable())"
    );
}

#[tokio::test]
async fn describes_what_is_declared_as_this_user_sees_it() {
    let active_admin = for_developers(
        active_admin()
            .resource(categories_with_products())
            .resource(products_resource()),
    );
    let app = mounted(active_admin).await;
    let (status, answer) = app
        .send("GET", REFERENCE, Some("dev"), None, Some("vi"))
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let resources = &answer["resources"];
    assert!(found(resources, "key", "vault_archive").is_none());

    let vaults = found(resources, "key", "vaults").unwrap();
    assert_eq!(vaults["table"], "vaults");
    assert_eq!(vaults["actions"], json!([]));
    assert!(found(&vaults["fields"], "key", "cost").is_none());
    assert!(found(&vaults["fields"], "key", "cost_badge").is_none());
    let password = found(&vaults["fields"], "key", "pw").unwrap();
    assert_eq!(password["kind"], "password");

    let products = found(resources, "key", "products").unwrap();
    let category = found(&products["fields"], "key", "category_id").unwrap();
    assert_eq!(category["targets"][0]["resource"], "categories");
    let categories = found(resources, "key", "categories").unwrap();
    assert_eq!(categories["related"][0]["resource"], "products");

    let (_, answer) = app.as_user("boss", "GET", REFERENCE, None).await;
    let vaults = found(&answer["resources"], "key", "vaults").unwrap();
    assert_eq!(vaults["actions"][0]["key"], "audit");
    assert_eq!(vaults["actions"][0]["requires"], "update");
    assert!(found(&vaults["fields"], "key", "cost").is_some());
}

#[tokio::test]
async fn shows_stored_ids_when_addresses_hide_them() {
    let active_admin = for_developers(
        active_admin()
            .obfuscate_ids(Sqids::default())
            .resource(categories_with_products())
            .resource(products_resource()),
    );
    let app = mounted(active_admin).await;
    let (status, category) = app
        .as_user("dev", "POST", CATEGORIES, Some(json!({ "name": "Mice" })))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{category}");
    let address = category["id"].as_str().unwrap();
    let (_, record) = raw(&app, "dev", &format!("{CATEGORIES}/{address}/raw")).await;
    assert_eq!(record["id"], 1);
    let status = app
        .as_user("dev", "GET", &format!("{CATEGORIES}/1/raw"), None)
        .await
        .0;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

struct Accounts;

impl CustomRepo for Accounts {
    fn columns(&self) -> Vec<SourceColumn> {
        [
            ("id", ColumnType::BigInteger),
            ("name", ColumnType::Text),
            ("api_secret", ColumnType::Text),
        ]
        .into_iter()
        .map(|(name, kind)| SourceColumn {
            name: name.into(),
            kind,
            nullable: false,
        })
        .collect()
    }

    async fn page(&self, _: SourceQuery) -> Result<SourcePage, String> {
        Ok(SourcePage {
            records: Vec::new(),
            total: 0,
        })
    }

    async fn find(&self, id: Id) -> Result<Option<Value>, String> {
        Ok((id.as_i64() == Some(1))
            .then(|| json!({ "id": 1, "name": "Ann", "api_secret": "SOURCE-SECRET" })))
    }
}

#[tokio::test]
async fn works_for_a_custom_source() {
    let accounts = Resource::custom("accounts", "Accounts", Accounts).field(Field::text("name"));
    let app = mounted(for_developers(active_admin().resource(accounts))).await;
    let (answer, record) = raw(&app, "dev", "/admin/api/resources/accounts/1/raw").await;
    assert_eq!(record["api_secret"], "[masked]");
    assert!(!answer.to_string().contains("SOURCE-SECRET"));
    let (_, answer) = app.as_user("dev", "GET", COLUMNS, None).await;
    let table = found(&answer["tables"], "key", "accounts").unwrap();
    assert!(table["table"].is_null());
    let (_, answer) = app.as_user("dev", "GET", REFERENCE, None).await;
    assert!(found(&answer["resources"], "key", "accounts").unwrap()["table"].is_null());
}

#[tokio::test]
async fn a_tenant_opens_only_its_own_records() {
    let identity = crate::tenancy::identity().await;
    let south_member = Arc::new(AtomicBool::new(true));
    let active_admin = crate::tenancy::active_admin(south_member)
        .await
        .developer_tools(|_, _| async { true });
    let app = App {
        router: active_admin.mount(Router::new(), &identity).unwrap(),
    };
    let south = "/admin/api/tenants/south/resources/products";
    let north = "/admin/api/tenants/north/resources/products";
    let (status, created) = app.post(south, item("South apple", "draft")).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");

    let url = format!("{south}/1/raw");
    assert_eq!(raw(&app, "admin", &url).await.1["name"], "South apple");
    // Not a member of that tenant, and no such record in their own.
    let (status, body) = app.as_user("staff", "GET", &url, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    let url = format!("{north}/1/raw");
    let (status, body) = app.as_user("staff", "GET", &url, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

/// Ask with an impersonation token.
async fn acting(app: &App, token: &str, url: &str) -> (StatusCode, Value) {
    let request = Request::builder()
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
async fn acting_as_someone_needs_the_tools_on_both_sides() {
    for (developers, status) in [
        (vec!["dev", "ann"], StatusCode::OK),
        (vec!["dev"], StatusCode::NOT_FOUND),
        (vec!["ann"], StatusCode::NOT_FOUND),
    ] {
        let ctx = context().await;
        ctx.db
            .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(users::Entity))
            .await
            .unwrap();
        users::ActiveModel {
            pid: Set("ann".into()),
            api_key: Set("ANN-SECRET".into()),
            ..Default::default()
        }
        .insert(&ctx.db)
        .await
        .unwrap();
        let id = users::Entity::find()
            .one(&ctx.db)
            .await
            .unwrap()
            .unwrap()
            .id;
        let users = Resource::new::<users::Entity, users::ActiveModel>("users", "Users")
            .field(Field::text("pid"))
            .impersonate(|_, _, _| async { true });
        let app = App {
            router: ActiveAdmin::new("Test")
                .open_by_default()
                .resource(users)
                .authorize(|_, pid| async move { pid == "dev" })
                .developer_tools(move |_, pid| {
                    let may = developers.contains(&pid.as_str());
                    async move { may }
                })
                .mount(Router::new(), &ctx)
                .unwrap(),
        };
        let start = format!("/admin/api/resources/users/{id}/impersonate");
        let (code, started) = app.as_user("dev", "POST", &start, None).await;
        assert_eq!(code, StatusCode::OK, "{started}");
        let token = started["token"].as_str().unwrap();
        let url = format!("/admin/api/resources/users/{id}/raw");
        let (code, answer) = acting(&app, token, &url).await;
        assert_eq!(code, status, "{answer}");
        assert!(!answer.to_string().contains("ANN-SECRET"));
    }
}

#[tokio::test]
async fn mount_refuses_wrong_masks() {
    let ctx = context().await;
    for (resource, wrong) in [
        (vaults_resource().mask_columns(&["nope"]), "isn't a column"),
        (vaults_resource().mask_columns(&["id"]), "names the record"),
        (
            vaults_resource().mask_columns(&["cost.inside"]),
            "needs a JSON or text column",
        ),
        (
            vaults_resource().mask_columns(&["settings."]),
            "needs a JSON or text column",
        ),
        (vaults_resource().mask_columns(&["memo", "memo"]), "twice"),
        (
            vaults_resource()
                .mask_columns(&["reset_token"])
                .unmask_columns(&["reset_token"]),
            "both masked and unmasked",
        ),
        (
            vaults_resource().unmask_columns(&["pw"]),
            "password or hidden field",
        ),
        (
            vaults_resource().unmask_columns(&["owner"]),
            "isn't masked for its name",
        ),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx)
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains(wrong), "{wrong}: {error}");
    }
}
