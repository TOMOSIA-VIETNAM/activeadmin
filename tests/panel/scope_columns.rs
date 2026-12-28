use activeadmin::Mount;
use activeadmin::{ActiveAdmin, ExportFormat, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::{json, Value};

use crate::support::{self, app_with, context, products::Column, products_resource, App, PRODUCTS};

#[tokio::test]
async fn scope_columns_use_declaration_order_and_apply_to_exports() {
    let app = app_with(
        products_resource()
            .scope("priced", "Priced", || {
                Condition::all().add(Column::Price.gte(2))
            })
            .scope_columns("priced", &["price", "name"])
            .scope("unmodified", "Unmodified", Condition::all)
            .export_formats(&[ExportFormat::Csv, ExportFormat::Json, ExportFormat::Xlsx]),
    )
    .await;
    app.product("Apple", 1).await;
    let pear = app.product("Pear", 2).await;
    let plum = app.product("Plum", 4).await;

    let (_, meta) = app.get("/admin/api/meta").await;
    let resource = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["name"] == "products")
        .unwrap();
    assert_eq!(resource["scopes"][0]["columns"], json!(["price", "name"]));
    assert!(resource["scopes"][1].get("columns").is_none());

    let (status, list) = app.get(&format!("{PRODUCTS}?scope=priced&sort=name")).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(support::names(&list), ["Pear", "Plum"]);
    let (_, show) = app.get(&format!("{PRODUCTS}/{pear}")).await;
    assert_eq!(show["status"], "draft");

    let (status, csv) = support::csv(&app, "?scope=priced&sort=name").await;
    assert_eq!(status, StatusCode::OK, "{csv}");
    assert_eq!(
        csv.trim_start_matches('\u{feff}')
            .lines()
            .collect::<Vec<_>>(),
        ["Price,Name", "2,Pear", "4,Plum"]
    );
    let (_, selected) = support::csv(&app, &format!("?scope=priced&ids={plum}&columns=name")).await;
    assert_eq!(
        selected
            .trim_start_matches('\u{feff}')
            .lines()
            .collect::<Vec<_>>(),
        ["Name", "Plum"]
    );
    assert_eq!(
        support::csv(&app, "?scope=priced&columns=id,price").await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        support::csv(&app, "?scope=missing").await.0,
        StatusCode::NOT_FOUND
    );
    let (_, csv) = support::csv(&app, "?scope=unmodified").await;
    assert!(csv
        .trim_start_matches('\u{feff}')
        .starts_with("ID,Name,Price,Status"));

    let (status, json) = app
        .get(&format!(
            "{PRODUCTS}/export?format=json&scope=priced&sort=name"
        ))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json,
        json!([{"price":2,"name":"Pear"},{"price":4,"name":"Plum"}])
    );
    let (status, headers, workbook) = app
        .raw(
            "GET",
            &format!("{PRODUCTS}/export?format=xlsx&scope=priced"),
            "admin",
            Vec::new(),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers["content-type"],
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
    );
    assert!(workbook.starts_with(b"PK"));
}

#[tokio::test]
async fn permissions_can_remove_every_column_from_a_scope() {
    let products = Resource::new::<support::products::Entity, support::products::ActiveModel>(
        "products", "Products",
    )
    .field(Field::text("description").visible_if(|_, pid| async move { pid == "admin" }))
    .scope("details", "Details", Condition::all)
    .scope_columns("details", &["description"])
    .exportable();
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(products)
        .resource(support::categories_resource())
        .authorize(|_, _| async { true });
    let app = App {
        router: active_admin.mount(Router::new(), &context().await).unwrap(),
    };
    let (_, admin) = app.get("/admin/api/meta").await;
    let (_, staff) = app.staff("GET", "/admin/api/meta", None).await;
    for (meta, expected) in [(admin, json!(["description"])), (staff, json!([]))] {
        let resource = meta["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["name"] == "products")
            .unwrap();
        assert_eq!(resource["scopes"][0]["columns"], expected);
    }
    for lang in ["en", "vi"] {
        let (_, locale) = app
            .send("GET", "/admin/api/locale", None, None, Some(lang))
            .await;
        let (status, body) = app
            .send(
                "GET",
                &format!("{PRODUCTS}/export?scope=details&columns=description"),
                Some("staff"),
                None,
                Some(lang),
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(
            body["errors"]["columns"],
            locale["messages"]["list.no_scope_columns"]
        );
        assert_ne!(body["errors"]["columns"], Value::Null);
    }
}

#[tokio::test]
async fn mount_refuses_incorrect_scope_columns() {
    let ctx = context().await;
    for (scope, columns, reason) in [
        ("missing", &["name"][..], "unknown scope"),
        ("priced", &[][..], "at least one column"),
        ("priced", &["name", "name"][..], "twice"),
        ("priced", &["missing"][..], "not an index field"),
        ("priced", &["description"][..], "not an index field"),
    ] {
        let active_admin = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                products_resource()
                    .scope("priced", "Priced", Condition::all)
                    .scope_columns(scope, columns),
            )
            .resource(support::categories_resource());
        let result = active_admin.mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(reason)),
            "{result:?}"
        );
    }
}
