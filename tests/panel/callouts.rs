//! Boxes of words above pages.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Callout, Resource};
use axum::Router;
use serde_json::{json, Value};

use crate::support::{categories_resource, context, products_resource, App, PRODUCTS};

/// A panel where `admin` and `guest` may both enter, with `products` as given.
async fn app(products: Resource, active_admin: impl FnOnce(ActiveAdmin) -> ActiveAdmin) -> App {
    let ctx = context().await;
    let base = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products)
        .resource(categories_resource())
        .authorize(|_, pid| async move { pid == "admin" || pid == "guest" });
    App {
        router: active_admin(base).mount(Router::new(), &ctx).unwrap(),
    }
}

fn products(meta: &Value) -> &Value {
    meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap()
}

fn texts(callouts: &Value) -> Vec<&str> {
    callouts
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["text"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn callouts_reach_the_interface_by_where_they_belong() {
    let own = products_resource()
        .callout(Callout::warning("Prices are being updated").link("Status", "/admin/categories"));
    let app = app(own, |s| {
        s.callout(Callout::info("Maintenance on Sunday").dismissible())
    })
    .await;
    let meta = app.get("/admin/api/meta").await.1;

    let panel = &meta["callouts"][0];
    assert_eq!(panel["text"], "Maintenance on Sunday");
    assert_eq!(panel["tone"], "info");
    assert_eq!(panel["dismissible"], true);
    assert_eq!(panel["link"], Value::Null);

    let own = &products(&meta)["callouts"][0];
    assert_eq!(own["tone"], "warning");
    assert_eq!(
        own["link"],
        json!({ "label": "Status", "url": "/admin/categories" })
    );
    assert_eq!(own["dismissible"], false);
    assert_eq!(own["on_record"], false);
    assert_eq!(own["id"].as_str().unwrap().len(), 16);
    assert_ne!(own["id"], panel["id"]);
    assert_eq!(texts(&meta["resources"][1]["callouts"]), Vec::<&str>::new());

    // Asked again, it is the same one, so what a user closed stays closed.
    let again = app.get("/admin/api/meta").await.1;
    assert_eq!(products(&again)["callouts"][0]["id"], own["id"]);
}

#[tokio::test]
async fn only_those_the_user_may_see_are_sent() {
    let app = app(products_resource(), |s| {
        s.callout(Callout::info("For the boss").authorize(|_, pid| async move { pid == "admin" }))
            .callout(Callout::info("For everyone"))
    })
    .await;
    let boss = app.as_user("admin", "GET", "/admin/api/meta", None).await.1;
    assert_eq!(texts(&boss["callouts"]), ["For the boss", "For everyone"]);
    let guest = app.as_user("guest", "GET", "/admin/api/meta", None).await.1;
    assert_eq!(texts(&guest["callouts"]), ["For everyone"]);
}

#[tokio::test]
async fn a_resource_callout_is_only_heard_by_those_who_may_read_it() {
    let own = products_resource()
        .callout(Callout::info("Secret"))
        .authorize(|_, pid, _| async move { pid == "admin" });
    let app = app(own, |s| s).await;
    let boss = app.as_user("admin", "GET", "/admin/api/meta", None).await.1;
    assert_eq!(texts(&products(&boss)["callouts"]), ["Secret"]);
    let guest = app.as_user("guest", "GET", "/admin/api/meta", None).await.1;
    assert!(!guest.to_string().contains("Secret"), "{guest}");
}

#[tokio::test]
async fn a_record_callout_comes_with_the_records_it_holds_for() {
    let own = products_resource().callout(
        Callout::error("Not for sale").only_when(|product| product["price"].as_i64() == Some(0)),
    );
    let app = app(own, |s| s).await;
    let free = app.product("Gift", 0).await;
    let dear = app.product("Mouse", 40).await;

    let meta = app.get("/admin/api/meta").await.1;
    let callout = &products(&meta)["callouts"][0];
    assert_eq!(callout["on_record"], true);
    let id = callout["id"].clone();

    let (_, row) = app.get(&format!("{PRODUCTS}/{free}")).await;
    assert_eq!(row["_callouts"], json!([id]));
    let (_, row) = app.get(&format!("{PRODUCTS}/{dear}")).await;
    assert_eq!(row.get("_callouts"), None);
    // The list does not carry them: they are for a record's own page.
    let (_, list) = app.get(PRODUCTS).await;
    assert!(!list.to_string().contains("_callouts"), "{list}");
}

#[tokio::test]
async fn refuses_a_callout_it_cannot_show() {
    for (callout, word) in [
        (Callout::info(" "), "no words"),
        (
            Callout::info("Hi").link("More", "javascript:alert(1)"),
            "link",
        ),
        (Callout::info("Hi").link("", "/admin"), "label"),
    ] {
        let ctx = context().await;
        let mounted = |resource: Resource, active_admin: ActiveAdmin| {
            active_admin
                .resource(resource)
                .authorize(|_, _| async { true })
                .mount(Router::new(), &ctx)
        };
        let on_panel = mounted(
            categories_resource(),
            ActiveAdmin::new("T")
                .open_by_default()
                .callout(callout.clone()),
        );
        assert!(on_panel.unwrap_err().to_string().contains(word));
        let on_resource = mounted(
            categories_resource().callout(callout),
            ActiveAdmin::new("T").open_by_default(),
        );
        assert!(on_resource.unwrap_err().to_string().contains(word));
    }
}

#[tokio::test]
async fn the_panel_has_no_records_to_bind_a_callout_to() {
    let ctx = context().await;
    let error = ActiveAdmin::new("T")
        .open_by_default()
        .callout(Callout::info("Hi").only_when(|_| true))
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(error.to_string().contains("only_when"), "{error}");
}
