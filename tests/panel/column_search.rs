use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource};
use axum::http::StatusCode;
use sea_orm::{ColumnTrait, Condition};
use serde_json::json;

use crate::support::{categories_with_products, context, names, products, App, PRODUCTS};

fn resource(price: Field) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").searchable().searchable_individually())
        .field(price)
        .field(
            Field::select("status", &[("draft", "Draft"), ("published", "Published")]).filterable(),
        )
        .field(Field::belongs_to("category_id", "categories", "name"))
}

#[tokio::test]
async fn individual_search_combines_with_shared_search_filters_and_row_access() {
    let resource = resource(
        Field::number("price")
            .searchable_individually()
            .visible_if(|_, pid| async move { pid != "restricted" }),
    )
    .authorize(|_, pid, action| async move {
        pid == "admin" || (pid != "denied" && action == Action::Read)
    })
    .rows(|_, pid| async move {
        if pid == "staff" {
            Condition::all().add(products::Column::Price.lt(90))
        } else {
            Condition::all()
        }
    });
    let app = App {
        router: ActiveAdmin::new("Column search")
            .open_by_default()
            .resource(resource)
            .resource(categories_with_products())
            .authorize(|_, _| async { true })
            .mount(axum::Router::new(), &context().await)
            .unwrap(),
    };
    let (parent, _) = app.category_with_product().await;
    let parent_id: i64 = parent.rsplit('/').next().unwrap().parse().unwrap();
    for (name, price, status, category) in [
        ("Mouse 100%", 12, "draft", Some(parent_id)),
        ("Mouse 100_ special", 19, "published", Some(parent_id)),
        ("Mouse 100% expensive", 92, "draft", Some(parent_id)),
        ("Mouse 100% elsewhere", 12, "draft", None),
        ("Trackpad 100%", 12, "draft", Some(parent_id)),
    ] {
        assert_eq!(
            app.post(
                PRODUCTS,
                json!({
                    "name": name, "price": price, "status": status, "category_id": category,
                })
            )
            .await
            .0,
            StatusCode::CREATED
        );
    }
    let search = "q=mouse&s.name=100%25&s.price=2&f.status=draft";
    let path = format!("{parent}/has_many/products/category_id?{search}");
    let (status, list) = app.staff("GET", &path, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(names(&list), ["Mouse 100%"]);
    let (status, list) = app.get(&format!("{PRODUCTS}?{search}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["total"], 3);
    assert_eq!(
        app.as_user("denied", "GET", &path, None).await.0,
        StatusCode::FORBIDDEN
    );
    let (status, error) = app.as_user("restricted", "GET", &path, None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(error["errors"]["s.price"].is_string());
    let (status, error) = app.get(&format!("{PRODUCTS}?s.status=draft")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(error["errors"]["s.status"].is_string());
}

#[tokio::test]
async fn rejects_individual_search_with_no_searchable_list_column() {
    let ctx = context().await;
    for field in [
        Field::number("price")
            .hide_on_index()
            .searchable_individually(),
        Field::computed("price", |_| json!(1)).searchable_individually(),
    ] {
        let Err(error) = ActiveAdmin::new("Column search")
            .open_by_default()
            .resource(resource(field))
            .resource(categories_with_products())
            .mount(axum::Router::new(), &ctx)
        else {
            panic!("mounted an invalid declaration");
        };
        assert!(
            error.to_string().contains("searchable_individually"),
            "{error}"
        );
    }
}
