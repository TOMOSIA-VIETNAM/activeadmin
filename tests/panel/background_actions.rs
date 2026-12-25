//! Actions that are queued and run in the background.

use activeadmin::Mount;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use activeadmin::{ActionResult, ActiveAdmin, CustomAction};
use axum::{http::StatusCode, Router};
use serde_json::{json, Value};

use crate::support::{app_with, categories_resource, context, products_resource, App, PRODUCTS};

const JOBS: &str = "/admin/api/jobs";

fn url(action: &str) -> String {
    format!("{PRODUCTS}/actions/{action}")
}

/// The jobs of the admin, once none of them is running.
async fn finished(app: &App) -> Vec<Value> {
    for _ in 0..200 {
        let jobs = app.get(JOBS).await.1["jobs"].as_array().unwrap().clone();
        if jobs.iter().all(|job| job["status"] != "running") {
            return jobs;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("a job never finished");
}

async fn products(app: &App, count: usize) -> Vec<i64> {
    let mut ids = Vec::new();
    for n in 0..count {
        ids.push(app.product(&format!("P{n}"), 1).await);
    }
    ids
}

#[tokio::test]
async fn a_finished_background_batch_keeps_typed_feedback() {
    let action = CustomAction::with_result("report", "Report", |action| async move {
        Ok(ActionResult::new()
            .info(format!("Checked {}", action.ids.len()))
            .warn("Review pending"))
    })
    .chunk(2);
    let app = app_with(products_resource().action(action)).await;
    let ids = products(&app, 3).await;
    assert_eq!(
        app.post(&url("report"), json!({ "ids": ids })).await.0,
        StatusCode::OK
    );
    let jobs = finished(&app).await;
    assert_eq!(jobs[0]["status"], "done");
    assert_eq!(jobs[0]["message"], "Checked 1");
    assert_eq!(
        jobs[0]["feedback"],
        json!([
            { "tone": "info", "message": "Checked 1" },
            { "tone": "warning", "message": "Review pending" }
        ])
    );
}

#[tokio::test]
async fn it_is_queued_at_once_and_runs_in_batches_in_order() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let action = CustomAction::new("touch", "Touch", move |_, ids| {
        let log = log.clone();
        async move {
            log.lock().unwrap().push(ids.len());
            Ok(format!("Touched {}", ids.len()))
        }
    })
    .chunk(2);
    let app = app_with(products_resource().action(action)).await;
    let ids = products(&app, 5).await;

    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["actions"][0]["background"], true);

    let (status, reply) = app.post(&url("touch"), json!({ "ids": ids })).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert_eq!(reply["queued"], true);
    assert_eq!(reply["message"], "Queued: Touch.");
    assert_eq!(reply["job"]["total"], 5);
    assert_eq!(reply["job"]["resource"], "products");

    let jobs = finished(&app).await;
    assert_eq!(jobs.len(), 1);
    let job = &jobs[0];
    assert_eq!(
        (
            job["status"].as_str(),
            job["done"].clone(),
            job["failed"].clone()
        ),
        (Some("done"), json!(5), json!(0))
    );
    assert_eq!(job["message"], "Touched 1");
    assert!(job["finished_at"].is_u64());
    assert_eq!(*seen.lock().unwrap(), [2, 2, 1]);
}

#[tokio::test]
async fn a_batch_that_fails_is_written_down_and_the_next_goes_ahead() {
    let action = CustomAction::new("touch", "Touch", |_, ids| async move {
        // The first batch holds the first two ids.
        if ids.len() == 2 && ids.iter().any(|id| id.to_string() == "1") {
            return Err("the database said no".to_string());
        }
        if ids.len() == 1 {
            panic!("a bug in the action");
        }
        Ok("fine".to_string())
    })
    .chunk(2);
    let app = app_with(products_resource().action(action)).await;
    let ids = products(&app, 5).await;
    let (status, _) = app.post(&url("touch"), json!({ "ids": ids })).await;
    assert_eq!(status, StatusCode::OK);

    let job = finished(&app).await.remove(0);
    assert_eq!(job["status"], "done");
    assert_eq!(
        (job["done"].clone(), job["failed"].clone()),
        (json!(2), json!(3))
    );
    assert_eq!(
        job["failures"],
        json!([
            { "batch": 1, "count": 2, "message": "the database said no" },
            { "batch": 3, "count": 1, "message": "stopped unexpectedly" },
        ])
    );
}

#[tokio::test]
async fn a_job_can_be_cancelled_and_stops_after_its_batch() {
    let action = CustomAction::new("slow", "Slow", |_, _| async move {
        tokio::time::sleep(Duration::from_millis(150)).await;
        Ok("ok".to_string())
    })
    .chunk(1);
    let app = app_with(products_resource().action(action)).await;
    let ids = products(&app, 6).await;
    let (_, reply) = app.post(&url("slow"), json!({ "ids": ids })).await;
    let id = reply["job"]["id"].as_str().unwrap().to_string();

    let (status, _) = app.post(&format!("{JOBS}/{id}/cancel"), json!({})).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let job = finished(&app).await.remove(0);
    assert_eq!(job["status"], "cancelled");
    let done = job["done"].as_u64().unwrap();
    assert!(done < 6, "{job}");
    assert_eq!(job["failed"], 0);
    // Nothing of a job that isn't there.
    let (status, _) = app.post(&format!("{JOBS}/nope/cancel"), json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn jobs_belong_to_the_user_who_queued_them() {
    let action = CustomAction::new("touch", "Touch", |_, _| async { Ok("ok".to_string()) });
    let app = app_with(products_resource().action(action.in_background())).await;
    let ids = products(&app, 2).await;
    let (_, reply) = app.post(&url("touch"), json!({ "ids": ids })).await;
    let id = reply["job"]["id"].as_str().unwrap().to_string();
    finished(&app).await;

    let (status, other) = app.as_user("someone", "GET", JOBS, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(other["jobs"], json!([]));
    let (status, _) = app
        .as_user(
            "someone",
            "POST",
            &format!("{JOBS}/{id}/cancel"),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // Nor without signing in.
    let (status, _) = app.send("GET", JOBS, None, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn who_may_run_it_is_decided_when_it_is_queued() {
    let ran = Arc::new(Mutex::new(0));
    let count = ran.clone();
    let action = CustomAction::new("touch", "Touch", move |_, _| {
        let count = count.clone();
        async move {
            *count.lock().unwrap() += 1;
            Ok("ok".to_string())
        }
    })
    .in_background()
    .allowed_if(|_, _| async { false });
    let app = app_with(products_resource().action(action)).await;
    let ids = products(&app, 1).await;
    let (status, _) = app.post(&url("touch"), json!({ "ids": ids })).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(app.get(JOBS).await.1["jobs"], json!([]));
    assert_eq!(*ran.lock().unwrap(), 0);
}

#[tokio::test]
async fn more_records_are_allowed_in_the_background_than_at_once() {
    let plain = CustomAction::new("touch", "Touch", |_, _| async { Ok("ok".to_string()) });
    let app = app_with(products_resource().action(plain.clone())).await;
    let ids = products(&app, 501).await;
    let (status, _) = app.post(&url("touch"), json!({ "ids": ids })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let app = app_with(products_resource().action(plain.in_background())).await;
    let ids = products(&app, 501).await;
    let (status, reply) = app.post(&url("touch"), json!({ "ids": ids })).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert_eq!(finished(&app).await[0]["done"], 501);
}

#[tokio::test]
async fn an_action_without_records_is_one_batch() {
    let action = CustomAction::with_context("sync", "Sync", |action| async move {
        Ok(format!("synced for {}", action.user_pid))
    })
    .standalone()
    .in_background();
    let app = app_with(products_resource().action(action)).await;
    let (status, reply) = app.post(&url("sync"), json!({ "ids": [] })).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let job = finished(&app).await.remove(0);
    assert_eq!(job["status"], "done");
    assert_eq!(
        (job["total"].clone(), job["done"].clone()),
        (json!(0), json!(0))
    );
    assert_eq!(job["message"], "synced for admin");
}

#[tokio::test]
async fn refuses_batches_that_make_no_sense() {
    let ctx = context().await;
    let touch = || CustomAction::new("touch", "Touch", |_, _| async { Ok("ok".to_string()) });
    for (action, said) in [
        (touch().chunk(0), "chunk"),
        (touch().chunk(10_001), "chunk"),
        (touch().standalone().chunk(10), "standalone"),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource().action(action))
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(error.contains("touch") && error.contains(said), "{error}");
    }
}

#[tokio::test]
async fn open_panels_are_told_of_a_background_batch() {
    let action = CustomAction::new("touch", "Touch", |_, _| async { Ok("ok".to_string()) });
    let (realtime, announced) = crate::support::announcements();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().action(action.in_background()))
        .resource(categories_resource())
        .realtime_with(realtime)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &context().await)
        .unwrap();
    let app = crate::support::App { router };
    let id = app.product("Lamp", 1).await;
    announced.take();
    let url = format!("{}/actions/touch", crate::support::PRODUCTS);
    app.post(&url, serde_json::json!({ "ids": [id] })).await;
    let mut told = Vec::new();
    for _ in 0..100 {
        told = announced.take();
        if !told.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(told, [format!("products/{id}")]);
}

#[tokio::test]
async fn one_user_can_only_run_so_many_jobs_at_once() {
    let gate = Arc::new(tokio::sync::Semaphore::new(0));
    let held = gate.clone();
    let action = CustomAction::new("wait", "Wait", move |_, _| {
        let held = held.clone();
        async move {
            let _ = held.acquire().await;
            Ok("Done".to_string())
        }
    })
    .in_background();
    let app = app_with(products_resource().action(action)).await;
    let body = json!({ "ids": products(&app, 1).await });
    for _ in 0..5 {
        let (status, reply) = app.post(&url("wait"), body.clone()).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
    }
    let (status, reply) = app.post(&url("wait"), body.clone()).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{reply}");
    gate.close();
    finished(&app).await;
    let (status, reply) = app.post(&url("wait"), body).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
}
