use activeadmin::ActiveAdmin;
use activeadmin::Mount;
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::json;

use crate::support::{categories_resource, context, products, products_resource, App, PRODUCTS};

#[tokio::test]
async fn lazy_association_keeps_the_normal_read_rules() {
    let app = App {
        router: ActiveAdmin::new("Associations")
            .open_by_default()
            .resource(categories_resource().has_many_lazy("products", "category_id"))
            .resource(
                products_resource()
                    .authorize(|_, pid, _| async move { pid != "guest" })
                    .rows(|_, pid| async move {
                        if pid == "staff" {
                            Condition::all().add(products::Column::Price.lt(10))
                        } else {
                            Condition::all()
                        }
                    }),
            )
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(
        meta["resources"][0]["has_many"],
        json!([
            { "resource": "products", "key": "category_id", "lazy": true }
        ])
    );
    let (_, guest) = app.as_user("guest", "GET", "/admin/api/meta", None).await;
    assert_eq!(guest["resources"][0]["has_many"], json!([]));

    let (category, _) = app.category_with_product().await;
    let parent: i64 = category.rsplit('/').next().unwrap().parse().unwrap();
    assert_eq!(
        app.post(
            PRODUCTS,
            json!({
                "name": "Keyboard", "price": 20, "status": "draft", "category_id": parent
            })
        )
        .await
        .0,
        StatusCode::CREATED
    );
    let related = format!("{category}/has_many/products/category_id");
    assert_eq!(app.get(&related).await.1["total"], 2);
    let (status, staff) = app.staff("GET", &related, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(staff["total"], 1);
    assert_eq!(staff["rows"][0]["name"], "Mouse");
    assert_eq!(
        app.as_user("guest", "GET", &related, None).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn mount_rejects_invalid_or_duplicate_lazy_associations() {
    let ctx = context().await;
    for (resource, reason) in [
        (
            categories_resource().has_many_lazy("products", "missing"),
            "missing",
        ),
        (
            categories_resource()
                .has_many("products", "category_id")
                .has_many_lazy("products", "category_id"),
            "registered twice",
        ),
    ] {
        let Err(error) = ActiveAdmin::new("Associations")
            .open_by_default()
            .resource(resource)
            .resource(products_resource())
            .mount(Router::new(), &ctx)
        else {
            panic!("mounted an invalid association");
        };
        assert!(error.to_string().contains(reason), "{error}");
    }
}
