//! Exercise the same Rust module shipped with the resource authoring skill.

use axum::{http::StatusCode, Router};
use serde_json::json;
use stationmaster::{CustomFilter, Station};

use crate::support::{context, App, PRODUCTS};

mod models {
    pub mod _entities {
        pub(crate) use crate::support::products;
    }
}

#[path = "../../skills/stationmaster-resource/assets/products.rs"]
mod sample;

#[tokio::test]
async fn the_skill_example_mounts_and_enforces_the_declared_rules() {
    let ctx = context().await;
    let app = App {
        router: Station::new("Skill example")
            .locales(&["en", "vi"])
            .resource(sample::resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let mouse = app.product("Mouse", 20).await;
    app.product("Keyboard", 5).await;
    let (status, page) = app
        .staff("GET", &format!("{PRODUCTS}?f.exact_name=Mouse"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["total"], 1);
    assert_eq!(page["rows"][0]["name"], "Mouse");
    let (status, result) = app
        .staff(
            "POST",
            &format!("{PRODUCTS}/actions/count_selected"),
            Some(json!({ "ids": [mouse] })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["message"], "1");
    assert_eq!(
        app.staff("POST", PRODUCTS, Some(json!({}))).await.0,
        StatusCode::FORBIDDEN
    );
    let (status, invalid) = app
        .send("POST", PRODUCTS, Some("admin"), Some(json!({})), Some("vi"))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(invalid["errors"]["name"], "Name không được để trống");
}

#[tokio::test]
async fn the_example_rejects_a_filter_with_a_field_key_at_mount() {
    let ctx = context().await;
    let resource = sample::resource().filter(CustomFilter::text("name", "Bad filter key", |_| {
        sea_orm::Condition::all()
    }));
    let error = Station::new("Skill example")
        .resource(resource)
        .mount(Router::new(), &ctx)
        .expect_err("mounted")
        .to_string();
    assert!(
        error.contains("filter `name` needs a key of its own"),
        "{error}"
    );
}
