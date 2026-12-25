//! Search that follows a belongs_to, and a query the resource writes itself.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::{json, Value};

use crate::support::{
    categories, categories_resource, category, context, names, products, App, CATEGORIES, PRODUCTS,
};

fn catalog(search_name: bool) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").searchable_if(search_name))
        .field(Field::number("price"))
        .field(Field::select(
            "status",
            &[("draft", "Draft"), ("published", "Published")],
        ))
        .field(Field::belongs_to("category_id", "categories", "name").searchable())
}

trait SearchableIf {
    fn searchable_if(self, on: bool) -> Self;
}

impl SearchableIf for Field {
    fn searchable_if(self, on: bool) -> Self {
        if on {
            self.searchable()
        } else {
            self
        }
    }
}

async fn app_of(products: Resource, categories: Resource) -> App {
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products.exportable())
        .resource(categories)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

async fn listed(app: &App, query: &str) -> Value {
    let (status, body) = app.get(&format!("{PRODUCTS}?{query}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

async fn place(app: &App, name: &str, shelf: &str) {
    let shelf = category(app, shelf).await;
    let (status, row) = app
        .post(
            PRODUCTS,
            json!({ "name": name, "price": 1, "status": "draft", "category_id": shelf }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
}

#[tokio::test]
async fn a_belongs_to_is_found_by_the_name_it_shows() {
    let app = app_of(catalog(true), categories_resource()).await;
    place(&app, "Hammer", "Cables").await;
    place(&app, "Mouse", "Tools").await;

    assert_eq!(names(&listed(&app, "q=cabl").await), ["Hammer"]);
    // The stored id is not what the box searches.
    assert_eq!(listed(&app, "q=1").await["total"], 0);
    let found = app.get("/admin/api/search?q=cabl").await.1;
    assert_eq!(found[0]["results"][0]["title"], "Hammer");

    let (_, _, csv) = app
        .raw(
            "GET",
            &format!("{PRODUCTS}/export?q=cabl"),
            "admin",
            Vec::new(),
        )
        .await;
    let csv = String::from_utf8(csv).unwrap();
    assert!(csv.contains("Hammer"), "{csv}");
    assert!(!csv.contains("Mouse"), "{csv}");
}

#[tokio::test]
async fn a_category_the_user_cannot_reach_cannot_be_searched_through() {
    let categories = categories_resource().rows(|_, pid| async move {
        if pid == "admin" {
            Rows::All
        } else {
            Condition::all()
                .add(categories::Column::Name.eq("Public"))
                .into()
        }
    });
    let app = app_of(catalog(true), categories).await;
    place(&app, "Widget", "Secret shelf").await;
    place(&app, "Pen", "Public").await;

    assert_eq!(names(&listed(&app, "q=secret").await), ["Widget"]);
    let (status, body) = app
        .staff("GET", &format!("{PRODUCTS}?q=secret"), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["total"], 0);
    assert_eq!(
        names(&{
            let (status, body) = app
                .staff("GET", &format!("{PRODUCTS}?q=widget"), None)
                .await;
            assert_eq!(status, StatusCode::OK, "{body}");
            body
        }),
        ["Widget"]
    );
}

#[tokio::test]
async fn no_reachable_display_does_not_return_every_row() {
    let categories =
        categories_resource().authorize(|_, pid, _: Action| async move { pid == "admin" });
    let app = app_of(catalog(false), categories).await;
    place(&app, "Hammer", "Cables").await;
    place(&app, "Mouse", "Tools").await;

    let (status, body) = app.staff("GET", &format!("{PRODUCTS}?q=cabl"), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["total"], 0);
    assert_eq!(listed(&app, "q=cabl").await["total"], 1);
}

#[tokio::test]
async fn list_where_on_the_other_resource_still_applies() {
    let categories = categories_resource()
        .list_where(|| Condition::all().add(categories::Column::Name.not_like("Old%")));
    let app = app_of(catalog(false), categories).await;
    place(&app, "Mouse", "Cables").await;
    let retired = category(&app, "Spare").await;
    let (status, row) = app
        .post(
            PRODUCTS,
            json!({ "name": "Hammer", "price": 1, "status": "draft", "category_id": retired }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let (status, body) = app
        .patch(
            &format!("{CATEGORIES}/{retired}"),
            json!({ "name": "Old cables" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    assert_eq!(names(&listed(&app, "q=cabl").await), ["Mouse"]);
}

#[tokio::test]
async fn search_with_matches_what_the_columns_do_not() {
    let products = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::select(
            "status",
            &[("draft", "Draft"), ("published", "Published")],
        ))
        .search_with(|q| Condition::all().add(products::Column::Name.eq(q)));
    let app = app_of(products, categories_resource()).await;
    place(&app, "Hammer", "Tools").await;

    assert_eq!(names(&listed(&app, "q=Hammer").await), ["Hammer"]);
    assert_eq!(listed(&app, "q=Ham").await["total"], 0);
    assert_eq!(app.get("/admin/api/meta").await.1["search"], true);
}

#[tokio::test]
async fn a_display_that_cannot_be_searched_is_refused_at_boot() {
    let ctx = context().await;
    let products = |field: Field| {
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
            .field(Field::text("name"))
            .field(field)
    };
    let cases = [
        (
            products(
                Field::belongs_to("category_id", "categories", "name").searchable_individually(),
            ),
            categories_resource(),
            "searchable_individually",
        ),
        (
            products(Field::belongs_to("category_id", "categories", "id").searchable()),
            categories_resource(),
            "searching a belongs_to follows a text display column",
        ),
        (
            products(Field::belongs_to("category_id", "categories", "name").searchable()),
            Resource::new::<categories::Entity, categories::ActiveModel>(
                "categories",
                "Categories",
            )
            .field(Field::password("name", |text| Ok(text.to_string()))),
            "searching a belongs_to follows a text display column",
        ),
    ];
    for (products, categories, expected) in cases {
        let Err(error) = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products)
            .resource(categories)
            .mount(Router::new(), &ctx)
        else {
            panic!("mounted an invalid declaration");
        };
        assert!(error.to_string().contains(expected), "{error}");
    }
}
