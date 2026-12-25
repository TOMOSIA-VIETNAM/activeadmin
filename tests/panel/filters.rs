//! Filters and scopes.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomFilter, Field, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{
    app_with, categories, categories_resource, context, flags, names, page, products,
    products_resource, App, CATEGORIES, PRODUCTS,
};

#[tokio::test]
async fn filters_combine_with_each_other_and_with_search() {
    let app = App::new().await;
    let (_, mice) = app.post(CATEGORIES, json!({ "name": "Mice" })).await;
    for (name, status, category) in [
        ("A", "draft", mice["id"].clone()),
        ("B", "published", mice["id"].clone()),
        ("C", "published", Value::Null),
    ] {
        let (status, row) = app
            .post(
                PRODUCTS,
                json!({ "name": name, "price": 1, "status": status, "category_id": category }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
    }
    let category = format!("f.category_id={}", mice["id"]);
    for (query, expected) in [
        ("f.status=published".to_string(), vec!["C", "B"]),
        (category.clone(), vec!["B", "A"]),
        (format!("f.status=published&{category}"), vec!["B"]),
        ("f.status=published&q=C".to_string(), vec!["C"]),
        // "All" in the dropdown sends nothing.
        ("f.status=".to_string(), vec!["C", "B", "A"]),
    ] {
        let (status, list) = app.get(&format!("{PRODUCTS}?{query}")).await;
        assert_eq!(status, StatusCode::OK, "{query}: {list}");
        assert_eq!(names(&list), expected, "{query}");
        assert_eq!(list["total"], expected.len(), "{query}");
    }
}

#[tokio::test]
async fn a_filter_that_cannot_apply_is_an_error() {
    let app = App::new().await;
    // A value that isn't a choice, a field not marked filterable, no such field.
    for (query, key) in [
        ("f.status=gone", "status"),
        ("f.category_id=abc", "category_id"),
        ("f.price=1", "price"),
        ("f.nope=1", "nope"),
    ] {
        let (status, body) = app.get(&format!("{PRODUCTS}?{query}")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{query}");
        assert!(body["errors"][key].is_string(), "{query}: {body}");
    }
}

#[tokio::test]
async fn filters_a_boolean_column() {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(flags::Entity))
        .await
        .unwrap();
    let resource = Resource::new::<flags::Entity, flags::ActiveModel>("flags", "Flags")
        .field(Field::text("name"))
        .field(Field::boolean("active").filterable());
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let url = "/admin/api/resources/flags";
    for (name, active) in [("on", true), ("off", false)] {
        app.post(url, json!({ "name": name, "active": active }))
            .await;
    }
    for (value, expected) in [("true", "on"), ("false", "off")] {
        let (_, list) = app.get(&format!("{url}?f.active={value}")).await;
        assert_eq!(names(&list), [expected]);
    }
}

#[tokio::test]
async fn refuses_to_filter_a_kind_that_cannot_be() {
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("Test").open_by_default().resource(
        Resource::new::<categories::Entity, categories::ActiveModel>("categories", "C")
            .field(Field::json("name").filterable()),
    );
    assert!(active_admin.mount(Router::new(), &ctx).is_err());
}

#[tokio::test]
async fn text_is_filtered_by_what_it_holds() {
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::select("status", &[("draft", "Draft")]))
        .field(Field::textarea("description").filterable());
    let app = app_with(resource).await;
    for (name, description) in [("A", "SKU ab-1"), ("B", "sku AB-2"), ("C", "100% wool_x")] {
        let body =
            json!({ "name": name, "price": 1, "status": "draft", "description": description });
        app.post(PRODUCTS, body).await;
    }
    for (typed, expected) in [
        ("ab-", vec!["B", "A"]),
        ("AB-1", vec!["A"]),
        // What `LIKE` would take for "anything" means itself.
        ("%25", vec!["C"]),
        ("l_x", vec!["C"]),
        ("_", vec!["C"]),
        ("nothing", vec![]),
        ("", vec!["C", "B", "A"]),
    ] {
        let (status, list) = app.get(&format!("{PRODUCTS}?f.description={typed}")).await;
        assert_eq!(status, StatusCode::OK, "{list}");
        assert_eq!(names(&list), expected, "{typed}");
    }
    // It isn't a range.
    let (status, _) = app.get(&format!("{PRODUCTS}?f.description.from=a")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn tabs_say_how_many_rows_each_would_show() {
    let app = app_with(scoped_products().count_scopes()).await;
    for (name, price, status) in [
        ("A", 1, "draft"),
        ("B", 50, "published"),
        ("C", 2, "published"),
    ] {
        let body = json!({ "name": name, "price": price, "status": status });
        app.post(PRODUCTS, body).await;
    }
    for (query, counts) in [
        ("", json!({ "": 3, "published": 2, "cheap": 2 })),
        // Whichever tab is open, under the same search and filters.
        (
            "scope=cheap&f.status=draft",
            json!({ "": 1, "published": 0, "cheap": 1 }),
        ),
        (
            "q=B&per_page=1",
            json!({ "": 1, "published": 1, "cheap": 0 }),
        ),
    ] {
        let list = app.get(&format!("{PRODUCTS}?{query}")).await.1;
        assert_eq!(list["scope_counts"], counts, "{query}: {list}");
    }

    let narrowed = scoped_products()
        .count_scopes()
        .default_scope("cheap")
        .without_all();
    let app = app_with(narrowed).await;
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["default_scope"], "cheap");
    assert_eq!(meta["resources"][0]["without_all"], true);
    let list = app.get(PRODUCTS).await.1;
    assert_eq!(list["scope_counts"], json!({ "published": 0, "cheap": 0 }));
}

/// Products whose status takes several options, and a filter of its own that does.
fn many_filtered() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").filterable())
        .field(Field::number("price").filterable())
        .field(
            Field::select(
                "status",
                &[
                    ("draft", "Draft"),
                    ("published", "Published"),
                    ("gone", "Gone"),
                ],
            )
            .filterable_many()
            .filter_default("draft,published"),
        )
        .filter(
            CustomFilter::multi_select(
                "size",
                "Size",
                &[("small", "Small"), ("big", "Big")],
                |picked| {
                    picked.iter().fold(Condition::any(), |any, size| {
                        any.add(match *size {
                            "small" => products::Column::Price.lt(10),
                            _ => products::Column::Price.gte(10),
                        })
                    })
                },
            )
            .default("small"),
        )
}

#[tokio::test]
async fn a_filter_may_take_several_options() {
    let app = app_with(many_filtered()).await;
    for (name, price, status) in [("A", 1, "draft"), ("B", 50, "published"), ("C", 2, "gone")] {
        let body = json!({ "name": name, "price": price, "status": status });
        app.post(PRODUCTS, body).await;
    }
    for (query, total) in [
        // A default is the panel's to set.
        ("", 3),
        ("f.status=draft", 1),
        ("f.status=draft,published", 2),
        ("f.size=small", 2),
        ("f.size=small,big&f.status=gone,published", 2),
    ] {
        let list = app.get(&format!("{PRODUCTS}?{query}")).await.1;
        assert_eq!(list["total"], total, "{query}: {list}");
    }
    // One unknown option spoils the lot.
    for query in [
        "f.status=draft,lost",
        "f.status=draft,",
        "f.size=small,huge",
    ] {
        let (status, body) = app.get(&format!("{PRODUCTS}?{query}")).await;
        assert_eq!(status, 422, "{query}: {body}");
    }

    let meta = app.get("/admin/api/meta").await.1;
    let resource = &meta["resources"][0];
    assert_eq!(resource["fields"][2]["filter_many"], true);
    assert_eq!(resource["fields"][2]["filter_default"], "draft,published");
    assert_eq!(resource["filters"][0]["many"], true);
    assert_eq!(resource["filters"][0]["default"], "small");
}

#[tokio::test]
async fn refuses_filters_that_cannot_work() {
    let ctx = context().await;
    let status = || Field::select("status", &[("draft", "Draft")]);
    let base = || Resource::new::<products::Entity, products::ActiveModel>("products", "Products");
    let size = || CustomFilter::select("size", "Size", &[("big", "Big")], |_| Condition::all());
    for (resource, said) in [
        (
            base().field(Field::text("name").filterable_many()),
            "only a `select`",
        ),
        (
            base().field(Field::select("status", &[("a,b", "A")]).filterable_many()),
            "can hold a `,`",
        ),
        (
            base().field(status().filterable().filter_default("gone")),
            "doesn't take",
        ),
        (
            base().field(status().filter_default("draft")),
            "doesn't take",
        ),
        (
            base().field(Field::number("price").filterable().filter_default("1")),
            "doesn't take",
        ),
        (base().filter(size().default("huge")), "doesn't take"),
        (
            base().filter(CustomFilter::multi_select(
                "size",
                "Size",
                &[("a,b", "A")],
                |_| Condition::all(),
            )),
            "can hold a `,`",
        ),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains(said), "{refused}");
    }
}

#[tokio::test]
async fn refuses_tabs_that_cannot_work() {
    let ctx = context().await;
    for (resource, said) in [
        (scoped_products().default_scope("nothing"), "no scope"),
        (scoped_products().without_all(), "needs a `default_scope`"),
        (products_resource().count_scopes(), "no scope to count"),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(categories_resource())
            .mount(Router::new(), &ctx)
            .expect_err("mounted")
            .to_string();
        assert!(refused.contains(said), "{refused}");
    }
}

fn scoped_products() -> Resource {
    products_resource()
        .scope("published", "Published", || {
            Condition::all().add(products::Column::Status.eq("published"))
        })
        .scope("cheap", "Cheap", || {
            Condition::any().add(products::Column::Price.lt(10))
        })
}

#[tokio::test]
async fn a_scope_narrows_the_list() {
    let app = app_with(scoped_products()).await;
    for (name, price, status) in [
        ("A", 1, "draft"),
        ("B", 50, "published"),
        ("C", 2, "published"),
    ] {
        app.post(
            PRODUCTS,
            json!({ "name": name, "price": price, "status": status }),
        )
        .await;
    }
    for (query, expected) in [
        ("", vec!["C", "B", "A"]),
        ("scope=", vec!["C", "B", "A"]),
        ("scope=published", vec!["C", "B"]),
        ("scope=cheap", vec!["C", "A"]),
        ("scope=cheap&f.status=draft", vec!["A"]),
        ("scope=published&q=B", vec!["B"]),
    ] {
        let (status, list) = app.get(&format!("{PRODUCTS}?{query}")).await;
        assert_eq!(status, StatusCode::OK, "{query}: {list}");
        assert_eq!(names(&list), expected, "{query}");
        assert_eq!(list["total"], expected.len(), "{query}");
    }
    let (status, _) = app.get(&format!("{PRODUCTS}?scope=nope")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(
        meta["resources"][0]["scopes"],
        json!([
            { "key": "published", "label": "Published" },
            { "key": "cheap", "label": "Cheap" },
        ])
    );
}

#[tokio::test]
async fn refuses_two_scopes_with_one_key() {
    let ctx = context().await;
    let resource =
        categories_resource()
            .scope("a", "A", Condition::all)
            .scope("a", "Again", Condition::all);
    let active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource);
    assert!(active_admin.mount(Router::new(), &ctx).is_err());
}

fn ranged_products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").sortable())
        .field(Field::number("price").filterable())
        .field(Field::select("status", &[("draft", "Draft")]))
        .field(Field::datetime("created_at").filterable())
}

/// The names a filtered list holds, in order.
async fn listed(app: &App, query: &str) -> Vec<String> {
    let (status, body) = app.get(&format!("{PRODUCTS}?sort=name&{query}")).await;
    assert_eq!(status, StatusCode::OK, "{query}: {body}");
    body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn filters_numbers_by_range() {
    let app = app_with(ranged_products()).await;
    for (name, price) in [("a", 5), ("b", 10), ("c", 20)] {
        app.post(
            PRODUCTS,
            json!({ "name": name, "price": price, "status": "draft" }),
        )
        .await;
    }
    assert_eq!(listed(&app, "f.price.from=10").await, ["b", "c"]);
    assert_eq!(listed(&app, "f.price.to=10").await, ["a", "b"]);
    assert_eq!(listed(&app, "f.price.from=6&f.price.to=19").await, ["b"]);
    assert_eq!(listed(&app, "f.price.from=&f.price.to=").await.len(), 3);

    for bad in [
        "f.price=10",
        "f.price.from=cheap",
        "f.price.from=1.5",
        "f.price.near=10",
        "f.name.from=a",
    ] {
        let (status, body) = app.get(&format!("{PRODUCTS}?{bad}")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {body}");
    }
}

#[tokio::test]
async fn filters_times_by_range_however_sqlite_wrote_them() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(ranged_products())
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    // As the database's own default writes them, and as the app does.
    ctx.db
        .execute_unprepared(
            "INSERT INTO products (name, price, status, created_at) VALUES \
             ('before', 1, 'draft', '2026-01-30 23:59:59'), \
             ('database', 1, 'draft', '2026-01-31 08:00:00'), \
             ('app', 1, 'draft', '2026-01-31T20:00:00+00:00'), \
             ('after', 1, 'draft', '2026-02-01 00:00:00')",
        )
        .await
        .unwrap();

    let day = "f.created_at.from=2026-01-31&f.created_at.to=2026-01-31";
    assert_eq!(listed(&app, day).await, ["app", "database"]);
    // A day in UTC+7 starts and ends seven hours earlier.
    let local =
        "f.created_at.from=2026-01-30T17:00:00.000Z&f.created_at.to=2026-01-31T16:59:59.999Z";
    assert_eq!(listed(&app, local).await, ["before", "database"]);
    let (status, _) = app.get(&format!("{PRODUCTS}?f.created_at.from=soon")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

fn custom_filtered() -> Resource {
    ranged_products()
        .filter(CustomFilter::select(
            "cost",
            "Cost",
            &[("cheap", "Cheap"), ("dear", "Dear")],
            |value| {
                let price = products::Column::Price;
                Condition::all().add(if value == "cheap" {
                    price.lt(10)
                } else {
                    price.gte(10)
                })
            },
        ))
        .filter(CustomFilter::text("starts", "Starts with", |text| {
            Condition::all().add(products::Column::Name.starts_with(text))
        }))
        .exportable()
}

#[tokio::test]
async fn an_apps_own_filters_narrow_the_list() {
    let app = app_with(custom_filtered()).await;
    for (name, price) in [("apple", 5), ("apricot", 20), ("banana", 30)] {
        app.post(
            PRODUCTS,
            json!({ "name": name, "price": price, "status": "draft" }),
        )
        .await;
    }
    assert_eq!(listed(&app, "f.cost=cheap").await, ["apple"]);
    assert_eq!(listed(&app, "f.starts=ap").await, ["apple", "apricot"]);
    // Together, and with a column's filter.
    assert_eq!(listed(&app, "f.cost=dear&f.starts=ap").await, ["apricot"]);
    assert_eq!(listed(&app, "f.cost=dear&f.price.to=25").await, ["apricot"]);
    assert_eq!(listed(&app, "f.cost=&f.starts=").await.len(), 3);
    let (_, text) = page(&app, &format!("{PRODUCTS}/export?f.cost=cheap")).await;
    assert_eq!(text.lines().count(), 2, "{text}");

    // Never a value that wasn't offered.
    let (status, body) = app.get(&format!("{PRODUCTS}?f.cost=free")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body["errors"]["cost"].is_string(), "{body}");

    let meta = app.get("/admin/api/meta").await.1;
    let filters = &meta["resources"][0]["filters"];
    assert_eq!(filters[0]["choices"][1]["label"], "Dear");
    assert_eq!(filters[1]["choices"], Value::Null);
}

#[tokio::test]
async fn refuses_a_filter_without_a_key_of_its_own() {
    let ctx = context().await;
    let filter = |key: &str| CustomFilter::text(key, "F", |_| sea_orm::Condition::all());
    for resource in [
        categories_resource().filter(filter("name")),
        categories_resource().filter(filter("a.b")),
        categories_resource()
            .filter(filter("a"))
            .filter(filter("a")),
    ] {
        let active_admin = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource);
        assert!(active_admin.mount(Router::new(), &ctx).is_err());
    }
}

#[tokio::test]
async fn a_belongs_to_filter_may_take_several_records() {
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name"))
        .field(Field::number("price"))
        .field(Field::select("status", &[("draft", "Draft")]))
        .field(Field::belongs_to("category_id", "categories", "name").filterable_many());
    let app = app_with(resource).await;
    let mut ids = Vec::new();
    for name in ["Mice", "Keys", "Pads"] {
        let (_, category) = app.post(CATEGORIES, json!({ "name": name })).await;
        ids.push(category["id"].to_string());
    }
    for (name, category) in [("A", &ids[0]), ("B", &ids[1]), ("C", &ids[2])] {
        let body = json!({
            "name": name, "price": 1, "status": "draft",
            "category_id": category.parse::<u64>().unwrap(),
        });
        let (status, row) = app.post(PRODUCTS, body).await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
    }
    for (query, expected) in [
        (ids[0].clone(), vec!["A"]),
        (format!("{},{}", ids[0], ids[2]), vec!["C", "A"]),
        (ids.join(","), vec!["C", "B", "A"]),
    ] {
        let (status, list) = app.get(&format!("{PRODUCTS}?f.category_id={query}")).await;
        assert_eq!(status, StatusCode::OK, "{query}: {list}");
        assert_eq!(names(&list), expected, "{query}");
    }
    // One that isn't an id spoils the lot.
    for query in [format!("{},abc", ids[0]), format!("{},", ids[0])] {
        let (status, body) = app.get(&format!("{PRODUCTS}?f.category_id={query}")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{query}: {body}");
    }
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["fields"][3]["filter_many"], true);
}

#[tokio::test]
async fn a_several_record_filter_offers_and_names_only_reachable_records() {
    let ctx = context().await;
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::text("name"))
                .field(Field::number("price"))
                .field(Field::select("status", &[("draft", "Draft")]))
                .field(Field::belongs_to("category_id", "categories", "name").filterable_many()),
        )
        .resource(categories_resource().rows(|_, pid| async move {
            if pid == "boss" {
                Rows::All
            } else {
                Condition::all()
                    .add(categories::Column::Name.ne("Secret"))
                    .into()
            }
        }))
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let mut ids = Vec::new();
    for name in ["Mice", "Secret"] {
        let id = app.boss_creates(CATEGORIES, json!({ "name": name })).await;
        ids.push(id.to_string());
    }
    let ids = ids.join(",");
    for (user, expected) in [("boss", vec!["Mice", "Secret"]), ("ann", vec!["Mice"])] {
        for query in ["any=1".to_string(), format!("any=1&ids={ids}")] {
            let url = format!("{PRODUCTS}/options/category_id?{query}");
            let (status, choices) = app.as_user(user, "GET", &url, None).await;
            assert_eq!(status, StatusCode::OK, "{choices}");
            let mut labels: Vec<_> = choices
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["label"].as_str().unwrap())
                .collect();
            labels.sort_unstable();
            assert_eq!(labels, expected, "{user} {query}");
        }
    }
}

#[tokio::test]
async fn several_choices_need_a_select_or_a_belongs_to() {
    let ctx = context().await;
    let active_admin = ActiveAdmin::new("Test").open_by_default().resource(
        Resource::new::<categories::Entity, categories::ActiveModel>("categories", "C")
            .field(Field::text("name").filterable_many()),
    );
    assert!(active_admin.mount(Router::new(), &ctx).is_err());
}
