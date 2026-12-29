//! Telling other systems about changes: signed, retried, written down.

use activeadmin::Mount;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use activeadmin::{ActiveAdmin, Event, Field, Panel, Resource, Tenant, Webhook};
use axum::{
    body::Bytes,
    http::{HeaderMap, StatusCode},
    Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use hmac::{Hmac, KeyInit, Mac};
use loco_rs::app::AppContext;
use sea_orm::{ConnectionTrait, DbBackend, EntityTrait, PaginatorTrait, QueryOrder, Schema};
use serde_json::{json, Value};

use crate::support::{accounts, categories_resource, context, products_resource, App, PRODUCTS};

pub mod admin_webhook_deliveries {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "admin_webhook_deliveries")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub delivery_id: String,
        pub url: String,
        pub event: String,
        pub resource: String,
        pub record_id: String,
        pub attempt: i32,
        pub status: Option<i32>,
        pub delivered: bool,
        pub response: Option<String>,
        #[sea_orm(default_expr = "Expr::current_timestamp()")]
        pub created_at: DateTimeUtc,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

use admin_webhook_deliveries as deliveries;

const SECRET: &str = "whsec_C2FVsBQIhrscChlQIMV+b5sSYspob7oD";
const LOG: &str = "/admin/api/webhook-deliveries";
const ALL: [Event; 3] = [Event::Created, Event::Updated, Event::Deleted];

#[derive(Clone)]
struct Got {
    headers: HeaderMap,
    body: String,
}

impl Got {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }

    fn header(&self, name: &str) -> &str {
        self.headers[name].to_str().unwrap()
    }
}

/// A server that keeps what it is sent. It answers with `answers` in turn,
/// then 200.
#[derive(Clone)]
struct Receiver {
    url: String,
    got: Arc<Mutex<Vec<Got>>>,
}

impl Receiver {
    async fn new(answers: &[u16]) -> Self {
        Self::slow(answers, Duration::ZERO).await
    }

    async fn slow(answers: &[u16], wait: Duration) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/hook", listener.local_addr().unwrap());
        let got = Arc::new(Mutex::new(Vec::new()));
        let answers = Arc::new(Mutex::new(answers.to_vec()));
        let kept = got.clone();
        let target = url.clone();
        let router = Router::new().fallback(move |headers: HeaderMap, body: Bytes| {
            let (kept, answers, target) = (kept.clone(), answers.clone(), target.clone());
            async move {
                let body = String::from_utf8(body.to_vec()).unwrap();
                kept.lock().unwrap().push(Got { headers, body });
                tokio::time::sleep(wait).await;
                let status = {
                    let mut answers = answers.lock().unwrap();
                    (!answers.is_empty()).then(|| answers.remove(0))
                };
                let status = StatusCode::from_u16(status.unwrap_or(200)).unwrap();
                // A redirect points back here, so following it would show.
                (status, [("location", target)], "x".repeat(5000))
            }
        });
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        Self { url, got }
    }

    fn hook(&self) -> Webhook {
        Webhook::new(&self.url).on(ALL).secret(SECRET)
    }

    fn all(&self) -> Vec<Got> {
        self.got.lock().unwrap().clone()
    }

    /// The first `count` requests, once they are in.
    async fn wait(&self, count: usize) -> Vec<Got> {
        for _ in 0..400 {
            if self.all().len() >= count {
                return self.all();
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("only {} of {count} requests arrived", self.all().len());
    }

    /// The requests after anything still on its way has had time to arrive.
    async fn settled(&self) -> Vec<Got> {
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.all()
    }
}

async fn database() -> AppContext {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(deliveries::Entity);
    ctx.db.execute(&table).await.unwrap();
    ctx
}

fn active_admin(resource: Resource) -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .webhook_deliveries::<deliveries::Entity, deliveries::ActiveModel>()
        .webhook_retries(3, Duration::from_millis(20))
        .authorize(|_, _| async { true })
}

#[tokio::test]
async fn roles_leave_the_fields_everybody_sees_in_the_data() {
    let receiver = Receiver::new(&[]).await;
    let ctx = database().await;
    let table =
        Schema::new(DbBackend::Sqlite).create_table_from_entity(crate::roles::admin_roles::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = active_admin(products_resource())
        .roles::<crate::roles::admin_roles::Entity, crate::roles::admin_roles::ActiveModel>()
        .webhook(receiver.hook())
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let role = |name: &str, superadmin: bool, hidden: &[&str], member: &str| {
        json!({
            "name": name,
            "superadmin": superadmin,
            "permissions": { "products": { "actions": ["read"], "hidden": hidden } },
            "members": [member],
        })
    };
    for role in [
        role("Admins", true, &[], "admin"),
        role("Readers", false, &["price"], "ann"),
    ] {
        let (status, made) = app.post("/admin/api/roles", role).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
    }
    app.product("Mouse", 5).await;
    let data = receiver.wait(1).await[0].json()["data"].clone();
    assert_eq!(data["name"], "Mouse", "{data}");
    assert!(data.get("price").is_none(), "{data}");
}

async fn app(resource: Resource, webhook: Webhook) -> (App, AppContext) {
    let ctx = database().await;
    let router = active_admin(resource)
        .webhook(webhook)
        .webhook_log(|_, pid| async move { pid == "admin" })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

/// The log, once it holds `count` attempts.
async fn logged(ctx: &AppContext, count: u64) -> Vec<deliveries::Model> {
    for _ in 0..400 {
        if deliveries::Entity::find().count(&ctx.db).await.unwrap() >= count {
            tokio::time::sleep(Duration::from_millis(100)).await;
            return deliveries::Entity::find()
                .order_by_asc(deliveries::Column::Id)
                .all(&ctx.db)
                .await
                .unwrap();
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the log never held {count} attempts");
}

/// Check a request as a receiver would, following Standard Webhooks.
fn verified(got: &Got) {
    let key = STANDARD
        .decode(SECRET.strip_prefix("whsec_").unwrap())
        .unwrap();
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&key).unwrap();
    let signed = format!(
        "{}.{}.{}",
        got.header("webhook-id"),
        got.header("webhook-timestamp"),
        got.body
    );
    mac.update(signed.as_bytes());
    let expected = format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()));
    assert_eq!(got.header("webhook-signature"), expected);
}

fn mouse() -> Value {
    json!({ "name": "Mouse", "price": 1, "status": "draft" })
}

#[tokio::test]
async fn creating_changing_and_deleting_are_sent_signed_and_written_down() {
    let receiver = Receiver::new(&[]).await;
    let (app, ctx) = app(products_resource(), receiver.hook()).await;

    let id = app.product("Mouse", 1).await;
    let url = format!("{PRODUCTS}/{id}");
    receiver.wait(1).await;
    app.patch(&url, json!({ "price": 2 })).await;
    receiver.wait(2).await;
    // Saving what's already there is not a change.
    app.patch(&url, json!({ "price": 2 })).await;
    let (status, _) = app.delete(&url).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    receiver.wait(3).await;
    let got = receiver.settled().await;
    assert_eq!(got.len(), 3);
    got.iter().for_each(verified);
    let bodies: Vec<Value> = got.iter().map(Got::json).collect();
    assert_eq!(bodies[0]["type"], "products.created");
    assert_eq!(bodies[0]["action"], "create");
    assert_eq!(bodies[0]["resource"], "products");
    assert_eq!(bodies[0]["id"], id);
    assert!(bodies[0]["timestamp"].as_str().unwrap().ends_with('Z'));
    assert_eq!(bodies[0]["data"]["name"], "Mouse");
    assert_eq!(bodies[1]["type"], "products.updated");
    assert_eq!(bodies[1]["data"]["price"], 2);
    assert_eq!(bodies[2]["type"], "products.deleted");
    assert_eq!(bodies[2]["data"]["price"], 2);
    assert_ne!(got[0].header("webhook-id"), got[1].header("webhook-id"));

    let rows = logged(&ctx, 3).await;
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].delivery_id, got[0].header("webhook-id"));
    assert_eq!(rows[0].event, "products.created");
    assert_eq!((rows[0].attempt, rows[0].status), (1, Some(200)));
    assert!(rows[0].delivered);
    // Only so much of an answer is kept.
    assert_eq!(rows[0].response.as_ref().unwrap().len(), 1000);
}

#[tokio::test]
async fn only_the_events_asked_for_are_sent() {
    let receiver = Receiver::new(&[]).await;
    let webhook = receiver.hook().on([Event::Deleted]);
    let (app, _) = app(products_resource(), webhook).await;
    let id = app.product("Mouse", 1).await;
    app.patch(&format!("{PRODUCTS}/{id}"), json!({ "price": 2 }))
        .await;
    app.delete(&format!("{PRODUCTS}/{id}")).await;
    receiver.wait(1).await;
    let got = receiver.settled().await;
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].json()["type"], "products.deleted");
}

#[tokio::test]
async fn bulk_edits_and_bulk_deletes_send_one_for_each_record() {
    let receiver = Receiver::new(&[]).await;
    let webhook = receiver.hook().on([Event::Updated, Event::Deleted]);
    let resource = products_resource().bulk_editable(&["price"]);
    let (app, _) = app(resource, webhook).await;
    let ids = [app.product("A", 1).await, app.product("B", 1).await];
    let (status, reply) = app
        .post(
            &format!("{PRODUCTS}/bulk"),
            json!({ "ids": ids, "changes": { "price": 5 } }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    receiver.wait(2).await;
    app.post(&format!("{PRODUCTS}/bulk-delete"), json!({ "ids": ids }))
        .await;
    let got = receiver.wait(4).await;
    let types: Vec<_> = got.iter().map(|g| g.json()["type"].clone()).collect();
    assert_eq!(types.iter().filter(|t| *t == "products.updated").count(), 2);
    assert_eq!(types.iter().filter(|t| *t == "products.deleted").count(), 2);
}

#[tokio::test]
async fn passwords_hidden_columns_and_guarded_fields_are_never_sent() {
    let receiver = Receiver::new(&[]).await;
    let resource = Resource::new::<accounts::Entity, accounts::ActiveModel>("accounts", "Accounts")
        .field(Field::text("email").visible_if(|_, pid| async move { pid == "admin" }))
        .field(Field::text("contact").for_column("email"))
        .field(Field::password("password", |raw| {
            Ok(format!("hashed:{raw}"))
        }))
        .field(Field::hidden("role"))
        // For the form only.
        .field(Field::json("settings").hide_on_index().hide_on_show())
        // Even a panel everyone happens to pass is a guarded one.
        .panel_with(
            Panel::new("Born")
                .fields([Field::date("born_on")])
                .visible_if(|_, _| async { true }),
        );
    let (app, ctx) = app(resource, receiver.hook()).await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(accounts::Entity);
    ctx.db.execute(&table).await.unwrap();
    let url = "/admin/api/resources/accounts";
    let (status, row) = app
        .post(
            url,
            json!({ "email": "a@b.test", "password": "sup3r-secret", "role": "boss", "born_on": "2000-01-02", "settings": { "api": "t0ken" } }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let got = receiver.wait(1).await;
    assert_eq!(got[0].json()["data"], json!({ "id": row["id"] }));
    for secret in [
        "a@b.test",
        "sup3r-secret",
        "hashed",
        "boss",
        "2000-01-02",
        "t0ken",
    ] {
        assert!(!got[0].body.contains(secret), "{secret}: {}", got[0].body);
    }
}

#[tokio::test]
async fn the_app_may_change_the_body_or_send_nothing() {
    let receiver = Receiver::new(&[]).await;
    let webhook = receiver.hook().payload(|event, mut body| {
        body["data"]["shop"] = "north".into();
        (event != Event::Updated).then_some(body)
    });
    let (app, _) = app(products_resource(), webhook).await;
    let id = app.product("Mouse", 1).await;
    receiver.wait(1).await;
    app.patch(&format!("{PRODUCTS}/{id}"), json!({ "price": 2 }))
        .await;
    let got = receiver.settled().await;
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].json()["data"]["shop"], "north");
    verified(&got[0]);
}

#[tokio::test]
async fn a_panic_in_the_apps_payload_does_not_fail_the_write() {
    let receiver = Receiver::new(&[]).await;
    let webhook = receiver.hook().payload(|_, _| panic!("a bug"));
    let (app, _) = app(products_resource(), webhook).await;
    app.product("Mouse", 1).await;
    assert!(receiver.settled().await.is_empty());
}

#[tokio::test]
async fn a_failed_delivery_is_tried_again_under_the_same_id() {
    let receiver = Receiver::new(&[500, 302]).await;
    let (app, ctx) = app(products_resource(), receiver.hook()).await;
    app.product("Mouse", 1).await;
    let rows = logged(&ctx, 3).await;
    let got = receiver.settled().await;
    assert_eq!((got.len(), rows.len()), (3, 3));
    got.iter().for_each(verified);
    let ids: Vec<_> = got.iter().map(|g| g.header("webhook-id")).collect();
    assert_eq!(ids, [ids[0]; 3]);
    let outcomes: Vec<_> = rows
        .iter()
        .map(|r| (r.attempt, r.status, r.delivered))
        .collect();
    assert_eq!(
        outcomes,
        [
            (1, Some(500), false),
            (2, Some(302), false),
            (3, Some(200), true)
        ]
    );
}

#[tokio::test]
async fn it_gives_up_after_the_retries_and_at_once_on_gone() {
    let receiver = Receiver::new(&[500; 9]).await;
    let (app_, ctx) = app(products_resource(), receiver.hook()).await;
    app_.product("Mouse", 1).await;
    logged(&ctx, 4).await;
    assert_eq!(receiver.settled().await.len(), 4);

    let gone = Receiver::new(&[410]).await;
    let (app_, ctx) = app(products_resource(), gone.hook()).await;
    app_.product("Mouse", 1).await;
    logged(&ctx, 1).await;
    assert_eq!(gone.settled().await.len(), 1);
}

#[tokio::test]
async fn a_slow_or_dead_receiver_does_not_hold_up_the_write() {
    let slow = Receiver::slow(&[], Duration::from_secs(8)).await;
    let ctx = database().await;
    let router = active_admin(products_resource())
        .webhook(slow.hook())
        // Nothing listens here.
        .webhook(
            Webhook::new("http://127.0.0.1:1/hook?token=t0ken")
                .on(ALL)
                .secret(SECRET),
        )
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let started = Instant::now();
    app.product("Mouse", 1).await;
    assert!(started.elapsed() < Duration::from_secs(4));
    slow.wait(1).await;
    let rows = logged(&ctx, 1).await;
    let dead = &rows[0];
    assert_eq!((dead.status, dead.delivered), (None, false));
    // The path or the query may carry a token: neither is logged.
    assert_eq!(dead.url, "http://127.0.0.1:1/…");
    assert!(!dead.response.as_ref().unwrap().contains("t0ken"));
}

#[tokio::test]
async fn the_log_is_for_those_the_app_names() {
    let receiver = Receiver::new(&[]).await;
    let (app, ctx) = app(products_resource(), receiver.hook()).await;
    let id = app.product("Mouse", 1).await;
    logged(&ctx, 1).await;

    let (status, log) = app.get(LOG).await;
    assert_eq!(status, StatusCode::OK, "{log}");
    let entry = &log["entries"][0];
    assert_eq!(entry["event"], "products.created");
    assert_eq!(entry["record"], id);
    assert_eq!(entry["exists"], true);
    assert_eq!(entry["delivered"], true);
    assert_eq!(app.get("/admin/api/meta").await.1["webhook_log"], true);

    assert_eq!(app.staff("GET", LOG, None).await.0, StatusCode::NOT_FOUND);
    let meta = app.staff("GET", "/admin/api/meta", None).await.1;
    assert_eq!(meta["webhook_log"], false);
    let (status, _) = app.send("GET", LOG, None, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_log_is_closed_without_a_rule() {
    let ctx = database().await;
    let router = active_admin(products_resource())
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    assert_eq!(app.get(LOG).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_log_shows_only_records_the_viewer_may_read() {
    let receiver = Receiver::new(&[]).await;
    let ctx = database().await;
    let resource = products_resource().rows(|_, pid| async move {
        if pid == "admin" {
            activeadmin::Rows::All
        } else {
            use sea_orm::ColumnTrait;
            activeadmin::Rows::from(
                sea_orm::Condition::all().add(crate::support::products::Column::Name.eq("Seen")),
            )
        }
    });
    let router = active_admin(resource)
        .webhook(receiver.hook())
        .webhook_log(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let seen = app.product("Seen", 1).await;
    app.product("Hidden", 1).await;
    logged(&ctx, 2).await;
    assert_eq!(app.get(LOG).await.1["entries"].as_array().unwrap().len(), 2);
    let theirs = app.staff("GET", LOG, None).await.1;
    let entries = theirs["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{theirs}");
    assert_eq!(entries[0]["record"], seen);
}

#[tokio::test]
async fn mount_refuses_webhooks_that_cannot_work() {
    let ctx = database().await;
    let hook = |url: &str| Webhook::new(url).on(ALL).secret(SECRET);
    let good = "https://example.test/hook";
    for (webhooks, said) in [
        (vec![hook("nope")], "URL"),
        (vec![hook("ftp://example.test/")], "URL"),
        (vec![hook("https://user:pass@example.test/")], "URL"),
        (vec![hook(good).on([])], "at least one event"),
        (
            vec![hook(good).on([Event::Created, Event::Created])],
            "twice",
        ),
        (vec![hook(good).secret("")], "secret"),
        (vec![hook(good).secret("plain text")], "secret"),
        (vec![hook(good).secret("whsec_c2hvcnQ=")], "secret"),
        (vec![hook(good), hook(good)], "same URL"),
    ] {
        let mut active_admin = active_admin(products_resource());
        for webhook in webhooks {
            active_admin = active_admin.webhook(webhook);
        }
        let error = active_admin
            .mount(Router::new(), &ctx)
            .expect_err(said)
            .to_string();
        assert!(error.contains(said), "{error}");
        assert!(
            !error.contains("plain text") && !error.contains("pass@"),
            "{error}"
        );
    }

    let without_log = || {
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource())
            .resource(categories_resource())
            .authorize(|_, _| async { true })
    };
    for (active_admin, said) in [
        (without_log().webhook(hook(good)), "webhook_deliveries"),
        (
            without_log().webhook_log(|_, _| async { true }),
            "webhook_deliveries",
        ),
        (
            without_log().webhook_deliveries::<accounts::Entity, accounts::ActiveModel>(),
            "delivery_id",
        ),
        (
            active_admin(products_resource()).webhook_retries(99, Duration::from_secs(1)),
            "webhook_retries",
        ),
    ] {
        let error = active_admin
            .mount(Router::new(), &ctx)
            .expect_err(said)
            .to_string();
        assert!(error.contains(said), "{error}");
    }
}

/// A mouse made in queue mode, with a SQLite queue: what is held before a
/// worker runs, and the log once it has. `redis` words the config as a Redis
/// queue's, which doesn't retry.
async fn queued(redis: bool) -> Vec<deliveries::Model> {
    use loco_rs::{
        bgworker::sqlt,
        config::{QueueConfig, WorkerMode},
    };

    let receiver = Receiver::new(&[500]).await;
    let mut ctx = database().await;
    let file = std::env::temp_dir().join(format!("webhooks-{}.sqlite", uuid::Uuid::new_v4()));
    let config: loco_rs::config::SqliteQueueConfig = serde_json::from_value(json!({
        "uri": format!("sqlite://{}?mode=rwc", file.display()),
        "poll_interval_sec": 1,
        "num_workers": 1,
    }))
    .unwrap();
    let queue = Arc::new(sqlt::create_provider(&config).await.unwrap());
    queue.setup().await.unwrap();
    ctx.config.workers.mode = WorkerMode::BackgroundQueue;
    ctx.config.queue = Some(if redis {
        QueueConfig::Redis(serde_json::from_value(json!({ "uri": "redis://unused" })).unwrap())
    } else {
        QueueConfig::Sqlite(config)
    });
    ctx.queue_provider = Some(queue.clone());
    let declared = || active_admin(products_resource()).webhook(receiver.hook());
    declared().connect_webhooks(&ctx, &queue).await.unwrap();
    let router = declared().mount(Router::new(), &ctx).unwrap();
    let app = App { router };

    app.product("Mouse", 1).await;
    // Nothing is sent until a worker takes the job.
    assert!(receiver.settled().await.is_empty());
    let dir = file.with_extension("dump");
    let dumped = queue.dump(&dir, None, None).await.unwrap();
    let held = std::fs::read_to_string(dumped).unwrap();
    assert!(held.contains("products.created"), "{held}");
    assert!(
        !held.contains("whsec_") && !held.contains(&SECRET[6..]),
        "{held}"
    );
    assert!(!held.contains(&receiver.url), "{held}");

    let worker = queue.clone();
    tokio::spawn(async move { worker.run(Vec::new()).await });
    let rows = logged(&ctx, 2).await;
    queue.shutdown().unwrap();
    let _ = std::fs::remove_file(file);
    let _ = std::fs::remove_dir_all(dir);
    rows
}

#[tokio::test]
async fn in_queue_mode_loco_keeps_the_job_and_retries_it() {
    for redis in [false, true] {
        let rows = queued(redis).await;
        let outcomes: Vec<_> = rows.iter().map(|r| (r.attempt, r.delivered)).collect();
        assert_eq!(outcomes, [(1, false), (2, true)], "redis: {redis}");
        assert_eq!(rows[0].delivery_id, rows[1].delivery_id);
    }
}

mod shelves {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "shelves")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub deleted_at: Option<DateTimeWithTimeZone>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

#[tokio::test]
async fn the_trash_says_deleted_and_restoring_says_updated() {
    let receiver = Receiver::new(&[]).await;
    let ctx = database().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(shelves::Entity);
    ctx.db.execute(&table).await.unwrap();
    let shelves = Resource::new::<shelves::Entity, shelves::ActiveModel>("shelves", "Shelves")
        .field(Field::text("name"))
        .soft_delete("deleted_at");
    let router = active_admin(shelves)
        .webhook(receiver.hook())
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let url = "/admin/api/resources/shelves";
    let (_, row) = app.post(url, json!({ "name": "Top" })).await;
    let record = format!("{url}/{}", row["id"]);
    receiver.wait(1).await;
    app.delete(&record).await;
    receiver.wait(2).await;
    let (status, reply) = app.post(&format!("{record}/restore"), json!({})).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{reply}");
    receiver.wait(3).await;
    app.delete(&format!("{record}?forever=1")).await;
    let got = receiver.wait(4).await;
    let said: Vec<_> = got[1..]
        .iter()
        .map(|g| (g.json()["type"].clone(), g.json()["action"].clone()))
        .collect();
    assert_eq!(
        said,
        [
            (json!("shelves.deleted"), json!("delete")),
            (json!("shelves.updated"), json!("restore")),
            (json!("shelves.deleted"), json!("force_delete")),
        ]
    );
}

#[tokio::test]
async fn a_tenants_deliveries_are_logged_in_its_own_database() {
    let receiver = Receiver::new(&[]).await;
    let (identity, north) = (database().await, database().await);
    let router = active_admin(products_resource())
        .tenants(
            [Tenant::new(
                "north",
                "North",
                activeadmin::context_of(&north.clone()),
            )],
            |_, _| async { vec!["north".to_string()] },
        )
        .webhook(receiver.hook())
        .mount(Router::new(), &identity)
        .unwrap();
    let app = App { router };
    let url = "/admin/api/tenants/north/resources/products";
    let (status, row) = app.post(url, mouse()).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(receiver.wait(1).await[0].json()["tenant"], "north");
    logged(&north, 1).await;
    assert_eq!(
        deliveries::Entity::find()
            .count(&identity.db)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn links_made_from_the_record_say_updated() {
    use crate::pivots::memberships;

    let receiver = Receiver::new(&[]).await;
    let ctx = database().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(memberships::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = crate::pivots::active_admin()
        .webhook_deliveries::<deliveries::Entity, deliveries::ActiveModel>()
        .webhook(receiver.hook().on([Event::Updated]))
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let id = app.product("Mouse", 1).await;
    let (_, category) = app
        .post(crate::support::CATEGORIES, json!({ "name": "Design" }))
        .await;
    let members = format!("{PRODUCTS}/{id}/many_to_many/members/members");
    let (status, reply) = app
        .post(
            &members,
            json!({ "id": category["id"].to_string(), "values": { "role": "lead" } }),
        )
        .await;
    assert!(status.is_success(), "{reply}");
    let got = receiver.wait(1).await;
    assert_eq!(got[0].json()["type"], "products.updated");
    assert_eq!(got[0].json()["data"]["members"], json!([category["id"]]));
}
