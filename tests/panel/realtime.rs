//! Open panels hear of changes, and only of records their user may see.

use activeadmin::Mount;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use activeadmin::{
    Action, ActiveAdmin, CustomAction, Field, Identity, Realtime, Resource, Rows, Sqids, Tenant,
};
use axum::{
    body::{to_bytes, Body, BodyDataStream},
    http::{Request, StatusCode},
    Router,
};
use futures_util::StreamExt;
use sea_orm::{ColumnTrait, Condition};
use serde_json::{json, Value};
use tower::ServiceExt;

use crate::support::{categories_resource, context, products, products_resource, PRODUCTS};

const STREAM: &str = "/admin/api/realtime";

/// Long enough for gathered changes to be told.
const WAIT: Duration = Duration::from_secs(5);
const QUIET: Duration = Duration::from_millis(1200);

/// A panel where `x-user` says who is asking, and `signed_out` ends it all.
fn active_admin(
    realtime: Realtime,
    signed_out: Arc<AtomicBool>,
    resource: Resource,
) -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(resource)
        .resource(categories_resource())
        .realtime_with(realtime)
        .authenticate(move |_, headers| {
            let user = headers
                .get("x-user")
                .and_then(|value| value.to_str().ok())
                .map(str::to_string)
                .filter(|_| !signed_out.load(Ordering::SeqCst));
            async move { user.map(Identity::from) }
        })
        .auth_paths("/login", "/logout")
        .authorize(|_, pid| async move { pid != "stranger" })
}

struct App {
    router: Router,
    realtime: Realtime,
    signed_out: Arc<AtomicBool>,
}

impl App {
    async fn of(resource: Resource) -> Self {
        Self::with(Realtime::new(), resource).await
    }

    async fn with(realtime: Realtime, resource: Resource) -> Self {
        let signed_out = Arc::new(AtomicBool::new(false));
        let router = active_admin(realtime.clone(), signed_out.clone(), resource)
            .mount(Router::new(), &context().await)
            .unwrap();
        Self {
            router,
            realtime,
            signed_out,
        }
    }

    async fn request(
        &self,
        user: &str,
        method: &str,
        url: &str,
        body: Value,
    ) -> axum::response::Response {
        let request = Request::builder()
            .method(method)
            .uri(url)
            .header("content-type", "application/json")
            .header("x-user", user)
            .header("x-activeadmin-request", "1")
            .body(Body::from(body.to_string()))
            .unwrap();
        self.router.clone().oneshot(request).await.unwrap()
    }

    async fn call(&self, user: &str, method: &str, url: &str, body: Value) -> Value {
        let response = self.request(user, method, url, body).await;
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        assert!(status.is_success(), "{method} {url}: {status} {body}");
        body
    }

    async fn product(&self, user: &str, name: &str, status: &str) -> i64 {
        let body = json!({ "name": name, "price": 1, "status": status });
        self.call(user, "POST", PRODUCTS, body).await["id"]
            .as_i64()
            .unwrap()
    }

    async fn update(&self, user: &str, id: i64, changes: Value) {
        self.call(user, "PATCH", &format!("{PRODUCTS}/{id}"), changes)
            .await;
    }

    async fn open(&self, user: &str, url: &str, watch: Value) -> Stream {
        let response = self
            .request(user, "POST", url, json!({ "watch": watch }))
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        let headers = response.headers();
        assert_eq!(headers["content-type"], "text/event-stream");
        assert_eq!(headers["x-accel-buffering"], "no");
        let mut stream = Stream {
            body: response.into_body().into_data_stream(),
            read: String::new(),
        };
        assert_eq!(stream.next().await.unwrap().0, "ready");
        stream
    }

    async fn watch(&self, user: &str, ids: &[i64]) -> Stream {
        self.open(
            user,
            STREAM,
            json!([{ "resource": "products", "ids": ids }]),
        )
        .await
    }
}

struct Stream {
    body: BodyDataStream,
    read: String,
}

impl Stream {
    /// The next event, or `None` once the stream has ended.
    async fn next(&mut self) -> Option<(String, Value)> {
        loop {
            if let Some((block, rest)) = self.read.split_once("\n\n") {
                let line = |start: &str| block.lines().find_map(|line| line.strip_prefix(start));
                let event = line("event: ").map(|name| {
                    let data = serde_json::from_str(line("data: ").unwrap()).unwrap();
                    (name.to_string(), data)
                });
                self.read = rest.to_string();
                match event {
                    Some(event) => return Some(event),
                    None => continue,
                }
            }
            let chunk = tokio::time::timeout(WAIT, self.body.next())
                .await
                .expect("something to be told")?;
            self.read
                .push_str(std::str::from_utf8(&chunk.unwrap()).unwrap());
        }
    }

    /// The ids of the next change to `products`.
    async fn changed(&mut self) -> Vec<i64> {
        let (name, data) = self.next().await.expect("an open stream");
        assert_eq!(name, "change", "{data}");
        // Which records, and nothing of what they hold.
        let ids = data["changes"][0]["ids"].clone();
        assert_eq!(
            data,
            json!({ "changes": [{ "resource": "products", "ids": ids }] })
        );
        serde_json::from_value(ids).unwrap()
    }

    async fn quiet(&mut self) {
        let told = tokio::time::timeout(QUIET, self.next()).await;
        assert!(told.is_err(), "{told:?}");
    }
}

fn published() -> Resource {
    products_resource().rows(|_, pid| async move {
        if pid == "ann" {
            Rows::Where(Condition::all().add(products::Column::Status.eq("published")))
        } else {
            Rows::All
        }
    })
}

#[tokio::test]
async fn others_changes_are_told_and_ones_own_are_not() {
    let app = App::of(products_resource()).await;
    let mut stream = app.watch("ann", &[]).await;
    app.product("ann", "Mine", "draft").await;
    stream.quiet().await;
    let id = app.product("bob", "Theirs", "draft").await;
    assert_eq!(stream.changed().await, [id]);
    app.update("bob", id, json!({ "price": 2 })).await;
    app.update("bob", id, json!({ "price": 3 })).await;
    assert_eq!(stream.changed().await, [id], "a burst is told once");
    app.call("bob", "DELETE", &format!("{PRODUCTS}/{id}"), json!({}))
        .await;
    assert_eq!(stream.changed().await, [id]);
}

#[tokio::test]
async fn only_records_within_ones_rows_are_told_of() {
    let app = App::of(published()).await;
    let shown = app.product("bob", "Shown", "published").await;
    let secret = app.product("bob", "Secret", "draft").await;
    // Saying that a hidden record is on screen earns nothing.
    let mut stream = app.watch("ann", &[shown, secret]).await;
    app.update("bob", secret, json!({ "price": 2 })).await;
    app.call("bob", "DELETE", &format!("{PRODUCTS}/{secret}"), json!({}))
        .await;
    let draft = app.product("bob", "Draft", "draft").await;
    stream.quiet().await;

    app.update("bob", draft, json!({ "status": "published" }))
        .await;
    assert_eq!(stream.changed().await, [draft], "it came into reach");
    app.update("bob", draft, json!({ "status": "draft" })).await;
    let left = stream.changed().await;
    assert_eq!(left, [draft], "it left");
    app.update("bob", draft, json!({ "price": 5 })).await;
    stream.quiet().await;

    app.call("bob", "DELETE", &format!("{PRODUCTS}/{shown}"), json!({}))
        .await;
    assert_eq!(stream.changed().await, [shown], "told as leaving is");
}

#[tokio::test]
async fn a_record_rule_that_refuses_reading_is_followed() {
    let resource = products_resource().authorize_record(|_, _, action, record| async move {
        action != Action::Read || record["status"] != "draft"
    });
    let app = App::of(resource).await;
    let mut stream = app.watch("ann", &[]).await;
    app.product("bob", "Draft", "draft").await;
    stream.quiet().await;
    let id = app.product("bob", "Out", "published").await;
    assert_eq!(stream.changed().await, [id]);
}

#[tokio::test]
async fn resources_on_one_table_hear_of_each_others_changes() {
    let other = Resource::new::<products::Entity, products::ActiveModel>("prices", "Prices")
        .field(Field::number("price"));
    let signed_out = Arc::new(AtomicBool::new(false));
    let realtime = Realtime::new();
    let router = active_admin(realtime.clone(), signed_out.clone(), products_resource())
        .resource(other)
        .mount(Router::new(), &context().await)
        .unwrap();
    let app = App {
        router,
        realtime,
        signed_out,
    };
    let id = app.product("bob", "Lamp", "draft").await;
    let mut stream = app.watch("ann", &[id]).await;
    app.call(
        "bob",
        "PATCH",
        &format!("/admin/api/resources/prices/{id}"),
        json!({ "price": 9 }),
    )
    .await;
    assert_eq!(stream.changed().await, [id]);
}

#[tokio::test]
async fn bulk_import_actions_and_the_apps_own_code_are_announced() {
    let resource = products_resource()
        .bulk_editable(&["price"])
        .importable(&["name", "price", "status"])
        .action(CustomAction::new("touch", "Touch", |_, _| async {
            Ok(String::new())
        }));
    let app = App::of(resource).await;
    let first = app.product("bob", "One", "draft").await;
    let second = app.product("bob", "Two", "draft").await;
    let mut stream = app.watch("ann", &[first, second]).await;
    let ids = json!([first, second]);

    let changes = json!({ "ids": ids, "changes": { "price": 7 } });
    app.call("bob", "POST", &format!("{PRODUCTS}/bulk"), changes)
        .await;
    assert_eq!(stream.changed().await, [first, second]);

    let url = format!("{PRODUCTS}/actions/touch");
    app.call("bob", "POST", &url, json!({ "ids": [second] }))
        .await;
    assert_eq!(stream.changed().await, [second]);

    let csv = "name,price,status\nThree,3,draft";
    let preview = app
        .call(
            "bob",
            "POST",
            &format!("{PRODUCTS}/import/preview"),
            json!({ "csv": csv }),
        )
        .await;
    let import = json!({ "csv": csv, "mapping": preview["mapping"], "token": preview["token"] });
    app.call("bob", "POST", &format!("{PRODUCTS}/import"), import)
        .await;
    assert_eq!(stream.changed().await.len(), 1);

    app.call(
        "bob",
        "POST",
        &format!("{PRODUCTS}/bulk-delete"),
        json!({ "ids": [first] }),
    )
    .await;
    assert_eq!(stream.changed().await, [first]);

    app.realtime.changed("products", second);
    assert_eq!(stream.changed().await, [second]);
}

#[tokio::test]
async fn too_much_at_once_is_answered_with_refresh() {
    let app = App::of(products_resource()).await;
    let mut stream = app.watch("ann", &[]).await;
    for id in 1..=1200i64 {
        app.realtime.changed("products", id);
    }
    assert_eq!(stream.next().await.unwrap().0, "refresh");
}

#[tokio::test]
async fn access_is_asked_again_while_the_stream_is_open() {
    // Signed out, with something to tell and with nothing.
    for quiet in [false, true] {
        let mut realtime = Realtime::new();
        if quiet {
            realtime = realtime.recheck_every(Duration::from_millis(100));
        }
        let app = App::with(realtime, products_resource()).await;
        let mut stream = app.watch("ann", &[]).await;
        app.signed_out.store(true, Ordering::SeqCst);
        if !quiet {
            app.realtime.changed("products", 1i64);
        }
        assert_eq!(stream.next().await, None);
    }

    // The resource taken away: the stream goes on, saying nothing of it.
    let closed = Arc::new(AtomicBool::new(false));
    let rule = closed.clone();
    let resource = products_resource().authorize(move |_, _, _| {
        let open = !rule.load(Ordering::SeqCst);
        async move { open }
    });
    let app = App::of(resource).await;
    let mut stream = app.watch("ann", &[1]).await;
    closed.store(true, Ordering::SeqCst);
    app.realtime.changed("products", 1i64);
    stream.quiet().await;
}

#[tokio::test]
async fn streams_are_capped_per_user_and_can_be_closed() {
    let capped = App::with(Realtime::new().streams_per_user(1), products_resource()).await;
    let mut first = capped.watch("ann", &[]).await;
    let mut other = capped.watch("bob", &[]).await;
    let mut second = capped.watch("ann", &[]).await;
    assert_eq!(first.next().await.unwrap().0, "replaced");
    assert_eq!(first.next().await, None);
    capped.realtime.close();
    assert_eq!(second.next().await, None);
    assert_eq!(other.next().await, None);
}

#[tokio::test]
async fn nothing_is_heard_of_a_resource_one_may_not_read() {
    let resource = products_resource().authorize(|_, pid, _| async move { pid != "ann" });
    let app = App::of(resource).await;
    let mut stream = app
        .open(
            "ann",
            STREAM,
            json!([{ "resource": "products", "ids": [1] }, { "resource": "nothing" }]),
        )
        .await;
    app.product("bob", "Lamp", "draft").await;
    stream.quiet().await;
}

#[tokio::test]
async fn refuses_strangers_and_malformed_requests() {
    let app = App::of(products_resource()).await;
    let watch = json!({ "watch": [] });
    for (user, status) in [
        ("stranger", StatusCode::FORBIDDEN),
        ("", StatusCode::UNAUTHORIZED),
    ] {
        let response = app.request(user, "POST", STREAM, watch.clone()).await;
        assert_eq!(response.status(), status);
    }
    let many: Vec<i64> = (0..501).collect();
    for body in [
        json!({}),
        json!({ "watch": "products" }),
        json!({ "watch": [{ "ids": [] }] }),
        json!({ "watch": [{ "resource": "products", "ids": many }] }),
    ] {
        let response = app.request("ann", "POST", STREAM, body).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert!(body["errors"]["watch"].is_string(), "{body}");
    }
}

#[tokio::test]
async fn a_tenants_changes_stay_within_it() {
    let realtime = Realtime::new();
    let tenants = [
        Tenant::new("north", "North", activeadmin::context_of(&context().await)),
        Tenant::new("south", "South", activeadmin::context_of(&context().await)),
    ];
    let router = active_admin(realtime.clone(), Arc::default(), products_resource())
        .tenants(tenants, |_, _| async {
            vec!["north".into(), "south".into()]
        })
        .mount(Router::new(), &context().await)
        .unwrap();
    let app = App {
        router,
        realtime,
        signed_out: Arc::default(),
    };
    let watch = json!([{ "resource": "products" }]);
    let url = |tenant: &str| format!("/admin/api/tenants/{tenant}/realtime");
    let mut north = app.open("ann", &url("north"), watch.clone()).await;
    let mut south = app.open("ann", &url("south"), watch).await;
    app.realtime.changed_in("north", "products", 4i64);
    app.realtime.changed("products", 5i64);
    assert_eq!(north.changed().await, [4]);
    south.quiet().await;
}

#[tokio::test]
async fn a_stream_that_opens_late_is_told_what_it_missed() {
    let app = App::of(products_resource()).await;
    let id = app.product("bob", "Lamp", "draft").await;
    let watch = json!([{ "resource": "products", "ids": [id] }]);
    let body = json!({ "watch": watch, "age": 60_000 });
    let response = app.request("ann", "POST", STREAM, body).await;
    let mut stream = Stream {
        body: response.into_body().into_data_stream(),
        read: String::new(),
    };
    assert_eq!(stream.next().await.unwrap().0, "ready");
    assert_eq!(stream.changed().await, [id]);
    // Without saying how old the page is, only what happens from now on.
    app.watch("ann", &[id]).await.quiet().await;
    let response = app
        .request("ann", "POST", STREAM, json!({ "watch": [], "age": "x" }))
        .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn hidden_ids_stay_hidden_on_the_stream() {
    let realtime = Realtime::new();
    let router = active_admin(realtime.clone(), Arc::default(), products_resource())
        .obfuscate_ids(Sqids::default())
        .mount(Router::new(), &context().await)
        .unwrap();
    let app = App {
        router,
        realtime,
        signed_out: Arc::default(),
    };
    let body = json!({ "name": "Lamp", "price": 1, "status": "draft" });
    let created = app.call("bob", "POST", PRODUCTS, body).await;
    let id = created["id"].as_str().unwrap().to_string();
    let watch = json!([{ "resource": "products", "ids": [id] }]);
    let mut stream = app.open("ann", STREAM, watch).await;
    let url = format!("{PRODUCTS}/{id}");
    app.call("bob", "PATCH", &url, json!({ "name": "Desk" }))
        .await;
    let (name, data) = stream.next().await.unwrap();
    assert_eq!(name, "change", "{data}");
    assert_eq!(data["changes"][0]["ids"], json!([id]));
}

#[tokio::test]
async fn there_is_no_stream_without_realtime() {
    let app = crate::support::App::new().await;
    let (status, _) = app.post(STREAM, json!({ "watch": [] })).await;
    assert!(matches!(
        status,
        StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED
    ));
    let (_, meta) = app.get("/admin/api/meta").await;
    assert!(meta.get("realtime").is_none());

    let app = App::of(products_resource()).await;
    let meta = app.call("ann", "GET", "/admin/api/meta", json!({})).await;
    assert_eq!(meta["realtime"], true);
}

#[tokio::test]
async fn mount_refuses_what_cannot_work() {
    let ctx = context().await;
    for (realtime, reason) in [
        (Realtime::new().streams_per_user(0), "streams_per_user"),
        (
            Realtime::new().recheck_every(Duration::ZERO),
            "recheck_every",
        ),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(categories_resource())
            .realtime_with(realtime)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(reason)),
            "{result:?}"
        );
    }
}
