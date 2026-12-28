use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, CustomAction, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::{json, Value};

use crate::support::{
    app_with, categories_resource, categories_with_products, context, products, App, CATEGORIES,
    PRODUCTS,
};

fn products_resource() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").searchable().searchable_individually())
        .field(Field::number("price"))
        .field(
            Field::select(
                "status",
                &[("draft", "Draft"), ("live", "Live"), ("gone", "Gone")],
            )
            .filterable()
            .facets(),
        )
        .field(
            Field::select("description", &[("a", "A"), ("b", "B")])
                .filterable_many()
                .facets()
                .visible_if(|_, pid| async move { pid == "admin" }),
        )
        .scope("live_only", "Live", || {
            Condition::all().add(products::Column::Status.eq("live"))
        })
        .authorize(|_, pid, action| async move { pid != "denied" || action != Action::Read })
        .rows(|_, pid| async move {
            if pid == "drafts_only" {
                Condition::all()
                    .add(products::Column::Status.eq("draft"))
                    .into()
            } else {
                Rows::All
            }
        })
}

async fn count(app: &crate::support::App, query: &str) -> Value {
    let (code, counts) = app
        .get(&format!("/admin/api/resources/products/facets?{query}"))
        .await;
    assert_eq!(code, 200, "{counts}");
    counts
}

#[tokio::test]
async fn each_choice_counts_what_the_other_narrowing_leaves() {
    let app = app_with(products_resource()).await;
    for (name, status, group) in [
        ("Mouse", "draft", "a"),
        ("Mousepad", "draft", "b"),
        ("Keyboard", "live", "a"),
        ("Cable", "live", "a"),
    ] {
        let (code, row) = app
            .post(
                PRODUCTS,
                json!({"name": name, "price": 1, "status": status, "description": group}),
            )
            .await;
        assert_eq!(code, 201, "{row}");
    }

    let all = count(&app, "").await;
    assert_eq!(all["status"], json!({"draft": 2, "live": 2}));
    assert_eq!(all["description"], json!({"a": 3, "b": 1}));

    // A field's own filter doesn't narrow its own counts; the others' does.
    let narrowed = count(&app, "f.status=draft").await;
    assert_eq!(narrowed["status"], json!({"draft": 2, "live": 2}));
    assert_eq!(narrowed["description"], json!({"a": 1, "b": 1}));
    let many = count(&app, "f.description=a,b&f.status=live").await;
    assert_eq!(many["description"], json!({"a": 2}));

    // The search narrows both.
    let searched = count(&app, "q=Mouse").await;
    assert_eq!(searched["status"], json!({"draft": 2}));
    // A column search and a scope do too. A scope that isn't there is refused,
    // rather than counted as every row.
    let column = count(&app, "s.name=Cable").await;
    assert_eq!(column["status"], json!({"live": 1}));
    let scoped = count(&app, "scope=live_only").await;
    assert_eq!(scoped["status"], json!({"live": 2}));
    assert_eq!(scoped["description"], json!({"a": 2}));
    assert_eq!(
        app.get("/admin/api/resources/products/facets?scope=nope")
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    // What a user may not reach is not counted, and a field they may not see
    // is left out, as it would be on the record and in its history.
    let (code, mine) = app
        .send(
            "GET",
            "/admin/api/resources/products/facets",
            Some("drafts_only"),
            None,
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(mine["status"], json!({"draft": 2}), "{mine}");
    assert!(mine.get("description").is_none(), "{mine}");
    assert_eq!(
        app.send(
            "GET",
            "/admin/api/resources/products/facets",
            Some("denied"),
            None,
            None,
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );

    // Only fields that asked have counts, and the list says which did.
    let (_, meta) = app.get("/admin/api/meta").await;
    let facets: Vec<&str> = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap()["fields"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["facets"] == true)
        .map(|f| f["key"].as_str().unwrap())
        .collect();
    assert_eq!(facets, ["status", "description"]);
    assert_eq!(all.as_object().unwrap().len(), 2);
}

#[tokio::test]
async fn mount_refuses_facets_on_what_cannot_be_counted_by_choice() {
    let ctx = context().await;
    for (wrong, why) in [
        (
            Field::select("status", &[("a", "A")]).facets(),
            "not filterable",
        ),
        (Field::text("description").filterable().facets(), "text"),
        (
            Field::select("status", &[("a", "A")])
                .filterable()
                .facets()
                .visible_when(|_| true),
            "not always shown",
        ),
        (
            Field::belongs_to("category_id", "categories", "name")
                .filterable()
                .facets(),
            "belongs_to",
        ),
    ] {
        let active_admin = ActiveAdmin::new("T")
            .open_by_default()
            .resource(
                Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                    .field(Field::text("name"))
                    .field(wrong),
            )
            .resource(categories_resource())
            .authorize(|_, _| async { true });
        let error = active_admin
            .mount(Router::new(), &ctx)
            .err()
            .unwrap_or_else(|| panic!("mount accepted {why}"))
            .to_string();
        assert!(error.contains("`facets` needs"), "{why}: {error}");
    }

    let hidden = ActiveAdmin::new("T")
        .open_by_default()
        .resource(
            Resource::singleton::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::select("status", &[("a", "A")]).filterable().facets()),
        )
        .resource(categories_resource())
        .authorize(|_, _| async { true });
    let error = hidden.mount(Router::new(), &ctx).unwrap_err().to_string();
    assert!(error.contains("`facets` needs"), "{error}");

    let action = ActiveAdmin::new("T")
        .open_by_default()
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::text("name"))
                .action(
                    CustomAction::with_input("go", "Go", |_, _, _| async { Ok("ok".into()) })
                        .field(Field::select("status", &[("a", "A")]).filterable().facets()),
                ),
        )
        .resource(categories_resource())
        .authorize(|_, _| async { true });
    let error = action.mount(Router::new(), &ctx).unwrap_err().to_string();
    assert!(
        error.contains("action fields cannot have `facets`"),
        "{error}"
    );
}

#[tokio::test]
async fn a_related_list_counts_only_the_rows_that_point_here() {
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(categories_with_products())
            .resource(products_resource().field(Field::belongs_to(
                "category_id",
                "categories",
                "name",
            )))
            .authorize(|_, _| async { true })
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let category = crate::support::category(&app, "One").await;
    app.product("Outside", 5).await;
    for (name, status) in [("Keyboard", "live"), ("Mouse", "draft")] {
        let (code, row) = app
            .post(
                PRODUCTS,
                json!({"name": name, "price": 1, "status": status, "category_id": category}),
            )
            .await;
        assert_eq!(code, StatusCode::CREATED, "{row}");
    }
    let url = format!("{CATEGORIES}/{category}/has_many/products/category_id/facets");
    let (code, counts) = app.get(&url).await;
    assert_eq!(code, StatusCode::OK, "{counts}");
    assert_eq!(counts["status"], json!({"live": 1, "draft": 1}), "{counts}");
    let (code, counts) = app.get(&format!("{url}?q=Key")).await;
    assert_eq!(code, StatusCode::OK, "{counts}");
    assert_eq!(counts["status"], json!({"live": 1}), "{counts}");
}
