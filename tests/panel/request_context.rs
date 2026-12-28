use activeadmin::Mount;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};

use activeadmin::{
    Action, ActiveAdmin, Card, Context, CustomAction, Field, RestApi, RestToken, Rows, Tenant,
};
use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use sea_orm::{EntityTrait, PaginatorTrait};
use serde_json::json;
use tower::ServiceExt;

use crate::support::{categories, categories_resource, context, App, CATEGORIES};

#[derive(Clone, Debug)]
struct Viewer {
    serial: usize,
    pid: String,
    locale: String,
}

type Trace = Arc<Mutex<Vec<(&'static str, String, Viewer)>>>;

fn observe(trace: &Trace, site: &'static str, ctx: &Context, pid: &str) -> Viewer {
    let request = ctx.request().unwrap();
    let viewer = ctx.shared::<Viewer>().unwrap();
    assert_eq!(viewer.pid, pid);
    assert_eq!(request.user_pid, pid);
    assert_eq!(request.locale, viewer.locale);
    trace
        .lock()
        .unwrap()
        .push((site, request.path.clone(), viewer.clone()));
    viewer.clone()
}

#[tokio::test]
async fn policies_fields_actions_and_cards_share_one_snapshot_per_request() {
    let host = context().await;
    let loads = Arc::new(AtomicUsize::new(0));
    let trace = Trace::default();
    let panel = ActiveAdmin::new("Shop")
        .open_by_default()
        .locales(&["en", "vi"])
        .context({
            let loads = loads.clone();
            move |ctx, pid| {
                let serial = loads.fetch_add(1, Ordering::SeqCst);
                async move {
                    tokio::task::yield_now().await;
                    assert!(ctx.host::<loco_rs::app::AppContext>().is_some());
                    assert!(ctx.shared::<Viewer>().is_none());
                    let request = ctx.request().unwrap();
                    assert!(matches!(request.method.as_str(), "GET" | "POST"));
                    assert!(request.tenant.is_none());
                    assert_eq!(request.user_pid, pid);
                    Viewer {
                        serial,
                        pid,
                        locale: request.locale.clone(),
                    }
                }
            }
        })
        .authorize({
            let trace = trace.clone();
            move |ctx, pid| {
                observe(&trace, "panel", &ctx, &pid);
                async { true }
            }
        })
        .resource(
            categories_resource()
                .field(Field::computed("viewer", |_| "Viewer".into()).visible_if({
                    let trace = trace.clone();
                    move |ctx, pid| {
                        observe(&trace, "field", &ctx, &pid);
                        async { true }
                    }
                }))
                .authorize({
                    let trace = trace.clone();
                    move |ctx, pid, _| {
                        observe(&trace, "permission", &ctx, &pid);
                        async { true }
                    }
                })
                .rows({
                    let trace = trace.clone();
                    move |ctx, pid| {
                        observe(&trace, "rows", &ctx, &pid);
                        async { Rows::All }
                    }
                })
                .action(
                    CustomAction::with_context("inspect", "Inspect", {
                        let trace = trace.clone();
                        move |action| {
                            let viewer = observe(&trace, "action", &action.ctx, &action.user_pid);
                            async move { Ok(format!("{} {}", viewer.pid, viewer.locale)) }
                        }
                    })
                    .standalone(),
                ),
        )
        .card(Card::value("viewer", "Viewer", {
            let trace = trace.clone();
            move |ctx| {
                let viewer = observe(&trace, "card", &ctx, &ctx.request().unwrap().user_pid);
                async move { Ok(format!("{} {}", viewer.pid, viewer.locale)) }
            }
        }));
    let app = App {
        router: panel.mount(Router::new(), &host).unwrap(),
    };
    let listing = format!("{CATEGORIES}?per_page=10");
    let (list, dashboard) = tokio::join!(
        app.send("GET", &listing, Some("admin"), None, Some("en")),
        app.send(
            "GET",
            "/admin/api/dashboard",
            Some("staff"),
            None,
            Some("vi")
        ),
    );
    assert_eq!(list.0, StatusCode::OK, "{}", list.1);
    assert_eq!(dashboard.0, StatusCode::OK, "{}", dashboard.1);
    assert_eq!(dashboard.1["cards"][0]["data"]["value"], "staff vi");
    let action_path = format!("{CATEGORIES}/actions/inspect");
    let (status, response) = app
        .send(
            "POST",
            &action_path,
            Some("staff"),
            Some(json!({"ids": []})),
            Some("vi"),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(response["message"], "staff vi");
    assert_eq!(loads.load(Ordering::SeqCst), 3);

    let observed = trace.lock().unwrap();
    let mut snapshots = std::collections::HashSet::new();
    for (path, expected) in [
        (CATEGORIES, &["panel", "field", "permission", "rows"][..]),
        ("/admin/api/dashboard", &["panel", "card"][..]),
        (action_path.as_str(), &["panel", "permission", "action"][..]),
    ] {
        let events: Vec<_> = observed.iter().filter(|(_, at, _)| at == path).collect();
        assert!(
            expected
                .iter()
                .all(|site| events.iter().any(|event| event.0 == *site)),
            "{events:?}"
        );
        let serial = events[0].2.serial;
        assert!(
            events.iter().all(|event| event.2.serial == serial),
            "{events:?}"
        );
        assert!(snapshots.insert(serial));
    }
}

#[tokio::test]
async fn tenant_rest_requests_keep_the_identity_and_tenant_handles_separate() {
    let identity = super::tenancy::identity().await;
    let tenant = context().await;
    let loads = Arc::new(AtomicUsize::new(0));
    let panel = ActiveAdmin::new("Shop")
        .open_by_default()
        .path("/office")
        .locales(&["en", "vi"])
        .tenants(
            [Tenant::new(
                "north",
                "North",
                activeadmin::context_of(&tenant),
            )],
            |ctx, pid| async move {
                assert_eq!(
                    ctx.shared::<String>().map(String::as_str),
                    Some("staff:north")
                );
                assert_eq!(pid, "staff");
                assert_eq!(categories::Entity::find().count(&ctx.db).await.unwrap(), 1);
                vec!["north".into()]
            },
        )
        .try_context({
            let loads = loads.clone();
            move |ctx, pid| {
                loads.fetch_add(1, Ordering::SeqCst);
                async move {
                    let request = ctx.request().unwrap();
                    assert_eq!(
                        request.path,
                        "/office/api/v1/tenants/north/resources/categories"
                    );
                    assert_eq!(request.locale, "vi");
                    assert_eq!(categories::Entity::find().count(&ctx.db).await.unwrap(), 1);
                    Ok(format!("{pid}:{}", request.tenant.as_deref().unwrap()))
                }
            }
        })
        .authorize(|ctx, _| async move { ctx.shared::<String>().is_some() })
        .resource(
            categories_resource().tenant_rows(|ctx, pid, tenant| async move {
                assert_eq!(ctx.shared::<String>(), Some(&format!("{pid}:{tenant}")));
                assert_eq!(categories::Entity::find().count(&ctx.db).await.unwrap(), 0);
                Rows::All
            }),
        )
        .rest_api(
            RestApi::new(|ctx, token| async move {
                assert!(ctx.request().is_none());
                (token == "test-token").then(|| {
                    RestToken::new("staff")
                        .tenant("north")
                        .allow("categories", &[Action::Read])
                })
            })
            .resource("categories", &[Action::Read]),
        );
    let router = panel.mount(Router::new(), &identity).unwrap();
    let reply = router
        .oneshot(
            Request::builder()
                .uri("/office/api/v1/tenants/north/resources/categories?page=1")
                .header("Authorization", "Bearer test-token")
                .header("X-Locale", "vi")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reply.status(), StatusCode::OK);
    assert_eq!(loads.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn context_failures_are_localized_and_never_reused_by_later_requests() {
    let host = context().await;
    let loads = Arc::new(AtomicUsize::new(0));
    let panel = ActiveAdmin::new("Shop")
        .open_by_default()
        .locales(&["en", "vi"])
        .try_context({
            let loads = loads.clone();
            move |_, _| {
                let call = loads.fetch_add(1, Ordering::SeqCst);
                async move {
                    if call < 2 {
                        Err("private lookup details".into())
                    } else {
                        Ok(call)
                    }
                }
            }
        })
        .authorize(|ctx, _| async move { ctx.shared::<usize>() == Some(&2) })
        .resource(categories_resource());
    let app = App {
        router: panel.mount(Router::new(), &host).unwrap(),
    };
    assert_eq!(app.get("/admin/api/locale").await.0, StatusCode::OK);
    assert_eq!(
        app.send("GET", CATEGORIES, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(loads.load(Ordering::SeqCst), 0);
    for (locale, message) in [
        ("en", "The panel could not prepare this request. Try again."),
        (
            "vi",
            "Trang quản trị không thể chuẩn bị yêu cầu này. Hãy thử lại.",
        ),
    ] {
        let (status, reply) = app
            .send("GET", CATEGORIES, Some("admin"), None, Some(locale))
            .await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(reply, json!({ "message": message }));
    }
    assert_eq!(app.get(CATEGORIES).await.0, StatusCode::OK);
    assert_eq!(loads.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn mount_refuses_two_context_builders() {
    let host = context().await;
    let error = ActiveAdmin::new("Shop")
        .open_by_default()
        .context(|_, _| async { 1 })
        .try_context(|_, _| async { Ok(2) })
        .mount(Router::new(), &host)
        .unwrap_err();
    assert!(error
        .to_string()
        .contains("a request context builder can only be declared once"));
}
