//! `belongs_to`, `has_many`, many-to-many, and picking among records.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{
    active_admin, admin_changes, categories, categories_resource, categories_with_products,
    category, context, limited_app, names, product_tags, products_resource, tags_field, App,
    CATEGORIES, PRODUCTS,
};

#[tokio::test]
async fn belongs_to_names_checks_and_protects_the_target() {
    let app = App::new().await;
    let (_, category) = app.post(CATEGORIES, json!({ "name": "Accessories" })).await;
    let category_url = format!("{CATEGORIES}/{}", category["id"]);

    let (_, choices) = app.get(&format!("{PRODUCTS}/options/category_id")).await;
    assert_eq!(
        choices,
        json!([{ "id": category["id"], "label": "Accessories" }])
    );

    let mut product = json!({ "name": "Mouse", "price": 1, "status": "draft", "category_id": 999 });
    let (status, body) = app.post(PRODUCTS, product.clone()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["errors"]["category_id"], "Category doesn't exist");

    product["category_id"] = category["id"].clone();
    let (status, created) = app.post(PRODUCTS, product).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");

    let (_, list) = app.get(PRODUCTS).await;
    assert_eq!(list["rows"][0]["_labels"]["category_id"], "Accessories");

    let (status, body) = app.delete(&category_url).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        body["message"],
        "Can't delete: used by 1 items in \"Products\""
    );

    app.delete(&format!("{PRODUCTS}/{}", created["id"])).await;
    assert_eq!(app.delete(&category_url).await.0, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn deleting_through_another_resource_of_the_table_is_still_protected() {
    let ctx = context().await;
    let groups = Resource::new::<categories::Entity, categories::ActiveModel>("groups", "Groups")
        .field(Field::text("name"));
    let app = App {
        router: active_admin()
            .resource(groups)
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, category) = app.post(CATEGORIES, json!({ "name": "Accessories" })).await;
    let (status, _) = app
        .post(
            PRODUCTS,
            json!({ "name": "Mouse", "price": 1, "status": "draft", "category_id": category["id"] }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let url = format!("/admin/api/resources/groups/{}", category["id"]);
    assert_eq!(app.delete(&url).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn has_many_lists_only_the_rows_pointing_at_the_record() {
    let ctx = context().await;
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource())
            .resource(categories_with_products())
            .authorize(|_, pid| async move { pid == "admin" })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, mice) = app.post(CATEGORIES, json!({ "name": "Mice" })).await;
    let (_, keyboards) = app.post(CATEGORIES, json!({ "name": "Keyboards" })).await;
    for (name, category) in [("A", &mice), ("B", &keyboards), ("C", &mice)] {
        let (status, row) = app
            .post(
                PRODUCTS,
                json!({ "name": name, "price": 1, "status": "draft", "category_id": category["id"] }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
    }

    let url = format!("{CATEGORIES}/{}/has_many/products/category_id", mice["id"]);
    let (status, list) = app.get(&url).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["total"], 2);
    assert_eq!(names(&list), ["C", "A"]);
    // Search and filters still apply, within those rows.
    assert_eq!(app.get(&format!("{url}?q=B")).await.1["total"], 0);
    let drafts = app.get(&format!("{url}?f.status=draft")).await.1;
    assert_eq!(names(&drafts), ["C", "A"]);
    let published = app.get(&format!("{url}?f.status=published")).await.1;
    assert_eq!(published["total"], 0);
    // A filter can't widen the list to another record's rows.
    let other = format!("{url}?f.category_id={}", keyboards["id"]);
    assert_eq!(app.get(&other).await.1["total"], 0);

    assert_eq!(
        app.send("GET", &url, Some("guest"), None, None).await.0,
        StatusCode::FORBIDDEN
    );
    for wrong in [
        format!("{CATEGORIES}/999/has_many/products/category_id"),
        format!("{CATEGORIES}/{}/has_many/products/price", mice["id"]),
    ] {
        assert_eq!(app.get(&wrong).await.0, StatusCode::NOT_FOUND, "{wrong}");
    }
}

#[tokio::test]
async fn nested_record_requires_the_declared_parent_and_preserves_history() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_changes::Entity))
        .await
        .unwrap();
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(
                products_resource()
                    .nested_in("categories", "category_id")
                    .authorize(|_, pid, action| async move {
                        pid != "no-child" && (pid != "read-only" || action == Action::Read)
                    })
                    .rows(|_, pid| async move {
                        if pid == "outside-child" {
                            Rows::None
                        } else {
                            Rows::All
                        }
                    }),
            )
            .resource(
                categories_with_products()
                    .authorize_association(|_, pid, _| async move { pid != "no-association" })
                    .authorize(|_, pid, _| async move { pid != "no-parent" })
                    .rows(|_, pid| async move {
                        if pid == "outside-parent" {
                            Rows::None
                        } else {
                            Rows::All
                        }
                    }),
            )
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (parent, flat) = app.category_with_product().await;
    let other = category(&app, "Other").await;
    let id = flat.rsplit('/').next().unwrap();
    let nested = format!("{parent}/children/products/{id}");
    let wrong = format!("{CATEGORIES}/{other}/children/products/{id}");
    let history = format!("{flat}/history");
    assert_eq!(app.get(&nested).await.1["name"], "Mouse");
    assert_eq!(app.get(&wrong).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        app.patch(&wrong, json!({ "price": 2 })).await.0,
        StatusCode::NOT_FOUND
    );
    for (pid, status) in [
        ("no-child", StatusCode::FORBIDDEN),
        ("no-parent", StatusCode::FORBIDDEN),
        ("outside-child", StatusCode::NOT_FOUND),
        ("outside-parent", StatusCode::NOT_FOUND),
        ("no-association", StatusCode::NOT_FOUND),
    ] {
        assert_eq!(
            app.send("GET", &nested, Some(pid), None, None).await.0,
            status,
            "{pid}"
        );
        assert_eq!(
            app.send(
                "PATCH",
                &nested,
                Some(pid),
                Some(json!({ "price": 2 })),
                None
            )
            .await
            .0,
            status,
            "{pid}"
        );
    }
    assert_eq!(
        app.send("GET", &nested, Some("read-only"), None, None)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        app.send(
            "PATCH",
            &nested,
            Some("read-only"),
            Some(json!({ "price": 2 })),
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(app.get(&flat).await.1["price"], 1);
    assert_eq!(
        app.patch(&nested, json!({ "category_id": other })).await.0,
        StatusCode::FORBIDDEN
    );
    let (status, saved) = app
        .put(
            &nested,
            json!({ "name": "Trackball", "price": 3, "status": "draft" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(app.get(&nested).await.1["name"], "Trackball");
    assert_eq!(
        app.patch(&nested, json!({ "price": 4 })).await.0,
        StatusCode::OK
    );
    let (_, entries) = app.get(&history).await;
    let actions: Vec<_> = entries
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| &entry["action"])
        .collect();
    assert_eq!(
        actions,
        [&json!("update"), &json!("update"), &json!("create")]
    );

    assert_eq!(
        app.patch(&flat, json!({ "category_id": other })).await.0,
        StatusCode::OK
    );
    assert_eq!(app.get(&nested).await.0, StatusCode::NOT_FOUND);
    assert_eq!(app.get(&wrong).await.1["price"], 4);
}

#[tokio::test]
async fn refuses_nested_records_without_a_matching_has_many_and_belongs_to() {
    let ctx = context().await;
    for (resource, key, parent) in [
        ("unknown", "category_id", categories_with_products()),
        ("products", "category_id", categories_with_products()),
        ("categories", "price", categories_with_products()),
        ("categories", "category_id", categories_resource()),
    ] {
        let result = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource().nested_in(resource, key))
            .resource(parent)
            .mount(Router::new(), &ctx);
        let Err(error) = result else {
            panic!("mounted {resource}.{key}")
        };
        assert!(error.to_string().contains("nested_in"), "{error}");
    }
}

#[tokio::test]
async fn refuses_a_has_many_without_a_matching_belongs_to() {
    let ctx = context().await;
    for (resource, key) in [("products", "price"), ("nothing", "category_id")] {
        let active_admin = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource())
            .resource(categories_resource().has_many(resource, key));
        assert!(
            active_admin.mount(Router::new(), &ctx).is_err(),
            "{resource}.{key}"
        );
    }
}

/// Products tagged with any number of categories.
async fn tagged_app() -> App {
    tagged_app_with_db().await.0
}

/// The same, handing out the context to reach its database.
async fn tagged_app_with_db() -> (App, AppContext) {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(product_tags::Entity))
        .await
        .unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().field(tags_field(("product_id", "category_id"))))
        .resource(categories_resource())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    (App { router }, ctx)
}

#[tokio::test]
async fn many_to_many_links_are_saved_named_and_replaced() {
    let app = tagged_app().await;
    let (red, new) = (category(&app, "Red").await, category(&app, "New").await);

    let (status, created) = app
        .post(
            PRODUCTS,
            json!({ "name": "Mouse", "price": 1, "status": "draft", "tags": [new, red.to_string(), red] }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["tags"], json!([red, new]));
    let url = format!("{PRODUCTS}/{}", created["id"]);
    let shown = app.get(&url).await.1;
    assert_eq!(shown["_labels"]["tags"], json!(["Red", "New"]));
    assert_eq!(
        app.get(PRODUCTS).await.1["rows"][0]["tags"],
        json!([red, new])
    );

    // A patch without `tags` leaves them; with it, replaces them.
    let (_, row) = app.patch(&url, json!({ "price": 2 })).await;
    assert_eq!(row["tags"], json!([red, new]));
    let (status, row) = app.patch(&url, json!({ "tags": [new] })).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    assert_eq!(row["tags"], json!([new]));
    let (_, row) = app.patch(&url, json!({ "tags": [] })).await;
    assert_eq!(row["tags"], json!([]));
}

#[tokio::test]
async fn many_to_many_refuses_what_does_not_exist_and_protects_what_is_linked() {
    let app = tagged_app().await;
    let red = category(&app, "Red").await;
    let product =
        |tags: Value| json!({ "name": "Mouse", "price": 1, "status": "draft", "tags": tags });

    for tags in [json!([red, 999]), json!("red"), json!(["x"])] {
        let (status, body) = app.post(PRODUCTS, product(tags.clone())).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{tags}");
        assert!(body["errors"]["tags"].is_string(), "{body}");
    }
    assert_eq!(app.get(PRODUCTS).await.1["total"], 0);

    let (_, created) = app.post(PRODUCTS, product(json!([red]))).await;
    let category_url = format!("{CATEGORIES}/{red}");
    assert_eq!(app.delete(&category_url).await.0, StatusCode::CONFLICT);
    // Deleting the product takes its links with it.
    let url = format!("{PRODUCTS}/{}", created["id"]);
    assert_eq!(app.delete(&url).await.0, StatusCode::NO_CONTENT);
    assert_eq!(app.delete(&category_url).await.0, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn refuses_a_wrong_many_to_many() {
    let ctx = context().await;
    for field in [
        tags_field(("product_id", "nope")),
        tags_field(("product_id", "category_id")).sortable(),
        tags_field(("product_id", "category_id")).filterable(),
    ] {
        let active_admin = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products_resource().field(field))
            .resource(categories_resource());
        assert!(active_admin.mount(Router::new(), &ctx).is_err());
    }
}

/// The database may refuse a delete because of a table the panel knows nothing
/// about. The record must then be left as it was.
#[tokio::test]
async fn a_refused_delete_keeps_the_links() {
    let (app, ctx) = tagged_app_with_db().await;
    let red = category(&app, "Red").await;
    let (_, product) = app
        .post(
            PRODUCTS,
            json!({ "name": "Mouse", "price": 1, "status": "draft", "tags": [red] }),
        )
        .await;
    let id = product["id"].as_i64().unwrap();
    for sql in [
        "CREATE TABLE orders (product_id integer NOT NULL REFERENCES products(id))".to_string(),
        format!("INSERT INTO orders VALUES ({id})"),
    ] {
        ctx.db.execute_unprepared(&sql).await.unwrap();
    }

    let url = format!("{PRODUCTS}/{id}");
    let (status, _) = app.delete(&url).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(app.get(&url).await.1["tags"], json!([red]));
}

/// What the `category_id` dropdown offers for a query string, by name.
async fn offered(app: &App, user: &str, query: &str) -> Vec<String> {
    let url = format!("{PRODUCTS}/options/category_id{query}");
    let (status, choices) = app.as_user(user, "GET", &url, None).await;
    assert_eq!(status, StatusCode::OK, "{choices}");
    choices
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["label"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn a_dropdown_with_many_records_can_be_searched() {
    let app = App::new().await;
    let oldest = category(&app, "Antique 100%").await;
    for n in 1..=60 {
        category(&app, &format!("Item {n}")).await;
    }

    // The newest fifty, so the oldest is only reached by searching.
    let first = offered(&app, "admin", "").await;
    assert_eq!(first.len(), 50);
    assert_eq!(first[0], "Item 60");
    assert_eq!(offered(&app, "admin", "?q=antique").await, ["Antique 100%"]);
    // `%` means itself, not "anything".
    assert_eq!(offered(&app, "admin", "?q=100%25").await, ["Antique 100%"]);
    assert_eq!(offered(&app, "admin", "?q=Item%205%25").await.len(), 0);
    // By id, as `#1` or `1`.
    assert!(offered(&app, "admin", &format!("?q=%23{oldest}"))
        .await
        .contains(&"Antique 100%".to_string()));
    assert_eq!(offered(&app, "admin", "?q=nothing").await.len(), 0);

    // Naming what's already chosen.
    let named = offered(&app, "admin", &format!("?ids={oldest},3,junk,9999")).await;
    assert_eq!(named, ["Item 2", "Antique 100%"]);
}

#[tokio::test]
async fn searching_a_dropdown_stays_within_reach() {
    let (app, _) = limited_app().await;
    let apples = app
        .boss_creates(CATEGORIES, json!({ "name": "Apples" }))
        .await;
    let bananas = app
        .boss_creates(CATEGORIES, json!({ "name": "Bananas" }))
        .await;

    assert_eq!(offered(&app, "boss", "?q=an").await, ["Bananas"]);
    for query in [
        "?q=an".to_string(),
        format!("?q={bananas}"),
        format!("?ids={bananas}"),
    ] {
        assert_eq!(offered(&app, "ann", &query).await.len(), 0, "{query}");
    }
    assert_eq!(
        offered(&app, "ann", &format!("?ids={apples},{bananas}")).await,
        ["Apples"]
    );
}
