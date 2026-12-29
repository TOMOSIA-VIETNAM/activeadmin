//! Downloading a list as CSV.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, ExportFormat};
use axum::{http::StatusCode, Router};
use sea_orm::ConnectionTrait;
use serde_json::json;

use crate::support::{
    app_with, categories_resource, category, context, csv, page, products_resource, App,
    CATEGORIES, PRODUCTS,
};

#[tokio::test]
async fn exports_what_the_list_shows_as_csv() {
    let app = app_with(products_resource().exportable()).await;
    let category = category(&app, "Mice, etc").await;
    for (name, status) in [("=HYPERLINK(1)", "draft"), ("Keyboard", "published")] {
        let (code, body) = app
            .post(
                PRODUCTS,
                json!({ "name": name, "price": -5, "status": status, "category_id": category }),
            )
            .await;
        assert_eq!(code, StatusCode::CREATED, "{body}");
    }

    let (status, headers, body) = app
        .raw(
            "GET",
            &format!("{PRODUCTS}/export?sort=name"),
            "admin",
            Vec::new(),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "text/csv; charset=utf-8");
    assert_eq!(
        headers["content-disposition"],
        "attachment; filename=\"products.csv\""
    );
    let text = String::from_utf8(body).unwrap();
    let lines: Vec<_> = text.trim_start_matches('\u{feff}').lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].starts_with("ID,Name,Price"), "{text}");
    // A formula is defused, a negative number is not, a comma is quoted, and
    // keys are written as words.
    assert!(lines[1].contains("'=HYPERLINK(1),-5,"), "{text}");
    assert!(lines[1].contains("\"Mice, etc\""), "{text}");
    assert!(lines[2].contains("Published"), "{text}");

    // The list's search applies.
    let found = csv(&app, "?q=Keyboard").await.1;
    assert_eq!(found.lines().count(), 2, "{found}");
}

#[tokio::test]
async fn exporting_is_off_unless_asked_for_and_needs_read() {
    let app = app_with(products_resource()).await;
    assert_eq!(csv(&app, "").await.0, StatusCode::NOT_FOUND);

    let locked = products_resource()
        .exportable()
        .authorize(|_, _, _| async { false });
    let app = app_with(locked).await;
    assert_eq!(csv(&app, "").await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn refuses_to_export_only_part_of_a_list() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(categories_resource().exportable())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    ctx.db
        .execute_unprepared(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10001) \
             INSERT INTO categories (name) SELECT 'c' || i FROM n",
        )
        .await
        .unwrap();
    let (status, body) = page(&app, &format!("{CATEGORIES}/export")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
}

/// Three products, A to C, priced 1 to 3, and their ids.
async fn three(resource: activeadmin::Resource) -> (App, Vec<i64>) {
    let app = app_with(resource).await;
    let mut ids = Vec::new();
    for (name, price) in [("A", 1), ("B", 2), ("C", 3)] {
        ids.push(app.product(name, price).await);
    }
    (app, ids)
}

fn lines(text: &str) -> Vec<String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::to_string)
        .collect()
}

#[tokio::test]
async fn the_columns_are_the_ones_asked_for() {
    let (app, ids) = three(products_resource().exportable()).await;
    let (status, text) = csv(&app, "?columns=id,price&sort=name").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        lines(&text),
        [
            "ID,Price".to_string(),
            format!("{},1", ids[0]),
            format!("{},2", ids[1]),
            format!("{},3", ids[2]),
        ]
    );
    // In the order the list has them, and the id is optional.
    let text = csv(&app, "?columns=price,name&sort=name").await.1;
    assert_eq!(lines(&text)[..2], ["Name,Price", "A,1"]);
    // Not a column of the export: a password, a typo, nothing at all.
    for columns in ["nope", "name,nope", "name,", ","] {
        let (status, body) = csv(&app, &format!("?columns={columns}")).await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{columns}: {body}"
        );
    }
}

#[tokio::test]
async fn only_the_rows_asked_for_are_exported() {
    let (app, ids) = three(products_resource().exportable()).await;
    let picked = format!("{},{}", ids[2], ids[0]);
    let text = csv(&app, &format!("?columns=name&ids={picked}&sort=name"))
        .await
        .1;
    assert_eq!(lines(&text), ["Name", "A", "C"]);
    // Within what the rest of the request lets through.
    let text = csv(&app, &format!("?columns=name&ids={picked}&q=C"))
        .await
        .1;
    assert_eq!(lines(&text), ["Name", "C"]);
    // Ids that aren't ids, or none, or too many.
    let many = (1..=501)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(",");
    for ids in [
        "abc".to_string(),
        format!("{},x", ids[0]),
        String::new(),
        many,
    ] {
        let (status, body) = csv(&app, &format!("?ids={ids}")).await;
        // An empty `ids` is no selection at all, as the list sends it.
        let expected = if ids.is_empty() {
            StatusCode::OK
        } else {
            StatusCode::UNPROCESSABLE_ENTITY
        };
        assert_eq!(status, expected, "{ids}: {body}");
    }
    // An id that isn't there is just not found.
    let text = csv(&app, "?columns=name&ids=9999").await.1;
    assert_eq!(lines(&text), ["Name"]);
}

#[tokio::test]
async fn a_list_comes_in_the_formats_the_resource_offers() {
    use activeadmin::ExportFormat::{Csv, Json, Xlsx};
    let (app, ids) = three(products_resource().export_formats(&[Json, Xlsx])).await;
    // The first is the usual one.
    let (status, headers, body) = app
        .raw(
            "GET",
            &format!("{PRODUCTS}/export?sort=name&columns=id,name,price"),
            "admin",
            Vec::new(),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "application/json");
    assert_eq!(
        headers["content-disposition"],
        "attachment; filename=\"products.json\""
    );
    let rows: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(rows[0], json!({ "id": ids[0], "name": "A", "price": 1 }));
    assert_eq!(rows.as_array().unwrap().len(), 3);

    let (status, headers, body) = app
        .raw(
            "GET",
            &format!("{PRODUCTS}/export?format=xlsx"),
            "admin",
            Vec::new(),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers["content-type"],
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
    );
    assert_eq!(
        headers["content-disposition"],
        "attachment; filename=\"products.xlsx\""
    );
    // A workbook is a zip.
    assert_eq!(&body[..4], b"PK\x03\x04");

    // Not one it offers, or none such.
    for format in ["csv", "pdf", "XLSX"] {
        let (status, _, _) = app
            .raw(
                "GET",
                &format!("{PRODUCTS}/export?format={format}"),
                "admin",
                Vec::new(),
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{format}");
    }
    // A plain `exportable` is CSV alone.
    let app = app_with(products_resource().exportable()).await;
    let (status, headers, _) = app
        .raw(
            "GET",
            &format!("{PRODUCTS}/export?format=json"),
            "admin",
            Vec::new(),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, headers2, _) = app
        .raw("GET", &format!("{PRODUCTS}/export"), "admin", Vec::new())
        .await;
    assert_eq!(headers2["content-type"], "text/csv; charset=utf-8");
    let _ = (headers, Csv);
}

#[tokio::test]
async fn the_panel_is_told_the_formats_and_columns() {
    use activeadmin::ExportFormat::{Csv, Xlsx};
    let app = app_with(products_resource().export_formats(&[Csv, Xlsx])).await;
    let meta = app.get("/admin/api/meta").await.1;
    let products = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap();
    assert_eq!(products["export"]["formats"], json!(["csv", "xlsx"]));
    let columns = products["export"]["columns"].as_array().unwrap();
    assert_eq!(columns[0], json!({ "key": "id", "label": "ID" }));
    assert!(
        columns
            .iter()
            .any(|c| c["key"] == "price" && c["label"] == "Price"),
        "{columns:?}"
    );
    // Nothing for a resource that can't be exported.
    let app = app_with(products_resource()).await;
    let meta = app.get("/admin/api/meta").await.1;
    let products = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap();
    assert_eq!(products["export"], json!(null));
}

#[tokio::test]
async fn refuses_formats_that_make_no_sense() {
    use activeadmin::ExportFormat::{Csv, Json};
    let ctx = context().await;
    for formats in [vec![], vec![Csv, Json, Csv]] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource().export_formats(&formats))
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap_err()
            .to_string();
        assert!(error.contains("export_formats"), "{error}");
    }
}

#[tokio::test]
async fn a_list_over_the_limit_is_made_in_the_background_and_kept_to_download() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(
            categories_resource()
                .export_in_background()
                .export_formats(&[ExportFormat::Csv, ExportFormat::Json]),
        )
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    ctx.db
        .execute_unprepared(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10001) \
             INSERT INTO categories (name) SELECT 'c' || i FROM n",
        )
        .await
        .unwrap();
    // Two picked rows are still answered with its file.
    let (status, body) = page(&app, &format!("{CATEGORIES}/export?ids=1,2")).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, reply) = app.get(&format!("{CATEGORIES}/export")).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{reply}");
    assert_eq!(reply["queued"], true);
    assert_eq!(reply["job"]["label"], "Export Categories");
    let id = reply["job"]["id"].as_str().unwrap().to_string();

    let mut job = reply["job"].clone();
    for _ in 0..400 {
        job = app.get("/admin/api/jobs").await.1["jobs"][0].clone();
        if job["status"] != "running" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert_eq!(job["status"], "done", "{job}");
    assert_eq!(job["done"], 10_001);
    assert_eq!(job["file"]["name"], "categories.csv");
    assert!(job["file"]["expires_at"].is_u64());

    let file = format!("/admin/api/jobs/{id}/file");
    let (status, headers, bytes) = app.raw("GET", &file, "admin", Vec::new()).await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers["content-disposition"]
        .to_str()
        .unwrap()
        .contains("categories.csv"));
    let text = String::from_utf8(bytes).unwrap();
    assert_eq!(text.trim_start_matches('\u{feff}').lines().count(), 10_002);
    let (_, reply) = app.get(&format!("{CATEGORIES}/export?format=json")).await;
    let json = format!(
        "/admin/api/jobs/{}/file",
        reply["job"]["id"].as_str().unwrap()
    );
    let mut made = Vec::new();
    for _ in 0..400 {
        let (status, _, bytes) = app.raw("GET", &json, "admin", Vec::new()).await;
        if status == StatusCode::OK {
            made = bytes;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let made: Vec<serde_json::Value> = serde_json::from_slice(&made).unwrap();
    assert_eq!(made.len(), 10_001);
    // Only the one who asked may fetch it.
    let (status, _, _) = app.raw("GET", &file, "someone", Vec::new()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = app
        .raw("GET", "/admin/api/jobs/nope/file", "admin", Vec::new())
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_kept_file_is_not_for_someone_who_may_no_longer_read_the_records() {
    let ctx = context().await;
    let allowed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let may = allowed.clone();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(
            categories_resource()
                .export_in_background()
                .authorize(move |_, _, _| {
                    let may = may.load(std::sync::atomic::Ordering::SeqCst);
                    async move { may }
                }),
        )
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    ctx.db
        .execute_unprepared(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10001) \
             INSERT INTO categories (name) SELECT 'c' || i FROM n",
        )
        .await
        .unwrap();
    let (status, reply) = app.get(&format!("{CATEGORIES}/export")).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{reply}");
    let file = format!(
        "/admin/api/jobs/{}/file",
        reply["job"]["id"].as_str().unwrap()
    );
    let mut status = StatusCode::NOT_FOUND;
    for _ in 0..400 {
        status = app.raw("GET", &file, "admin", Vec::new()).await.0;
        if status == StatusCode::OK {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert_eq!(status, StatusCode::OK);
    allowed.store(false, std::sync::atomic::Ordering::SeqCst);
    let (status, _, _) = app.raw("GET", &file, "admin", Vec::new()).await;
    assert!(status.is_client_error(), "{status}");
}
