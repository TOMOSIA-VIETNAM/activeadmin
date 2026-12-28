//! `Pagination::Cursor`: previous and next pages found by the rows next to
//! them.

use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, Pagination, Resource, RestApi, RestToken, Rows};
use axum::{http::StatusCode, Router};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use loco_rs::app::AppContext;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema, Statement};
use serde_json::{json, Value};

use crate::support::{
    active_admin, categories_resource, context, csv, products, products_resource, App, CATEGORIES,
    PRODUCTS,
};

mod readings {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "readings")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: Uuid,
        pub value: Option<f64>,
        pub taken: Option<bool>,
        pub created_at: DateTimeWithTimeZone,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

const READINGS: &str = "/admin/api/resources/readings";

/// Every column can be sorted by.
fn sortable() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").searchable().sortable())
        .field(Field::number("price").sortable().filterable())
        .field(
            Field::select("status", &[("draft", "Draft"), ("published", "Published")])
                .sortable()
                .filterable(),
        )
        .field(Field::textarea("description").sortable())
        .field(Field::belongs_to("category_id", "categories", "name").sortable())
        .field(Field::datetime("created_at").sortable())
}

async fn mounted(ctx: &AppContext, resource: Resource) -> App {
    mounted_beside(ctx, resource, categories_resource()).await
}

async fn mounted_beside(ctx: &AppContext, resource: Resource, categories: Resource) -> App {
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(resource)
        .resource(categories)
        .authorize(|_, pid| async move { pid != "nobody" })
        .mount(Router::new(), ctx)
        .unwrap();
    App { router }
}

/// Rows full of ties and `NULL`s, with times written the two ways SQLite holds
/// them.
async fn seed(ctx: &AppContext) {
    for id in 1..=14_i64 {
        let name = ["O'Brien", "Zoë", "NULL", "a?b $1", "", "Mì", "B"][(id % 7) as usize];
        let description = (id % 3 != 0).then(|| format!("d{}", id % 4));
        let category = (id % 4 != 1).then_some(if id % 3 == 0 { 2 } else { 1 });
        let created = match id % 4 {
            0 => "2024-01-01 10:00:00".to_string(),
            1 => "2024-01-01T10:00:00+00:00".to_string(),
            2 => "2024-01-01T10:00:00.500+00:00".to_string(),
            _ => format!("2024-01-0{} 09:00:00", 1 + id % 3),
        };
        ctx.db
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "INSERT INTO products (id, name, price, status, description, category_id, \
                 created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
                [
                    id.into(),
                    name.into(),
                    (id % 3).into(),
                    if id % 2 == 0 { "draft" } else { "published" }.into(),
                    description.into(),
                    category.into(),
                    created.into(),
                ],
            ))
            .await
            .unwrap();
    }
}

async fn run(ctx: &AppContext, sql: &str) {
    ctx.db.execute_unprepared(sql).await.unwrap();
}

fn ids(list: &Value) -> Vec<String> {
    let rows = list["rows"].as_array().expect("rows");
    rows.iter().map(|row| row["id"].to_string()).collect()
}

async fn ok(app: &App, url: &str) -> Value {
    let (status, body) = app.get(url).await;
    assert_eq!(status, StatusCode::OK, "{url}: {body}");
    body
}

fn with(url: &str, cursor: &Value) -> String {
    let joint = if url.contains('?') { '&' } else { '?' };
    format!("{url}{joint}cursor={}", cursor.as_str().expect("a cursor"))
}

/// Follow `next` to the end and `previous` back to the start, returning the
/// ids in the list's order as seen each way.
async fn walk(app: &App, url: &str) -> (Vec<String>, Vec<String>) {
    let mut page = ok(app, url).await;
    assert_eq!(page["cursors"]["previous"], json!(null), "{url}");
    assert_eq!(page["total"], json!(null));
    let mut forward = ids(&page);
    while !page["cursors"]["next"].is_null() {
        assert_eq!(page["more"], true);
        page = ok(app, &with(url, &page["cursors"]["next"])).await;
        forward.extend(ids(&page));
        assert!(forward.len() < 100, "{url} goes round in circles");
    }
    let mut back = ids(&page);
    while !page["cursors"]["previous"].is_null() {
        page = ok(app, &with(url, &page["cursors"]["previous"])).await;
        back.splice(0..0, ids(&page));
        assert!(back.len() < 100, "{url} goes round in circles");
    }
    (forward, back)
}

/// Both walks show what one long numbered page does.
async fn walks_match(ctx: &AppContext, resource: fn() -> Resource, url: &str, asked: &[&str]) {
    let categories = || match url.starts_with(CATEGORIES) {
        true => categories_resource().has_many("products", "category_id"),
        false => categories_resource(),
    };
    let all = mounted_beside(ctx, resource().per_page(100), categories()).await;
    let paged = resource().per_page(3).pagination(Pagination::Cursor);
    let paged = mounted_beside(ctx, paged, categories()).await;
    for asked in asked {
        let url = format!("{url}?{asked}");
        let expected = ids(&ok(&all, &url).await);
        assert!(expected.len() > 3, "{url} has one page only");
        let (forward, back) = walk(&paged, &url).await;
        assert_eq!(forward, expected, "forward: {url}");
        assert_eq!(back, expected, "back: {url}");
    }
}

#[tokio::test]
async fn walking_both_ways_shows_every_row_once_in_order() {
    let ctx = context().await;
    seed(&ctx).await;
    walks_match(
        &ctx,
        sortable,
        PRODUCTS,
        &[
            "",
            "sort=name",
            "sort=-name,price",
            "sort=description",
            "sort=-description",
            "sort=category_id,-price",
            "sort=-category_id,description",
            "sort=description,category_id,-name",
            "sort=created_at",
            "sort=-created_at,price",
            "sort=status,-category_id,name",
            "sort=price&q=b",
            "sort=-price&f.status=draft",
            "sort=name&f.price.from=1",
        ],
    )
    .await;
}

#[tokio::test]
async fn uuid_ids_floats_and_booleans_are_compared_exactly() {
    let ctx = context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    ctx.db
        .execute(&schema.create_table_from_entity(readings::Entity))
        .await
        .unwrap();
    let values = [
        Some(0.1 + 0.2),
        Some(0.3),
        None,
        Some(-1e300),
        Some(1.0 / 3.0),
        Some(0.300_000_000_000_000_1),
        Some(5.0),
        None,
        Some(0.3),
    ];
    for (n, value) in values.into_iter().enumerate() {
        use sea_orm::{ActiveModelTrait, ActiveValue::Set};
        readings::ActiveModel {
            id: Set(sea_orm::prelude::Uuid::from_u128(
                (n as u128 * 7919) << 96 | 1,
            )),
            value: Set(value),
            taken: Set((n % 3 != 0).then_some(n % 2 == 0)),
            created_at: Set(format!("2024-01-01T10:00:00.00000{}+00:00", n % 3)
                .parse()
                .unwrap()),
        }
        .insert(&ctx.db)
        .await
        .unwrap();
    }
    let readings = || {
        Resource::new::<readings::Entity, readings::ActiveModel>("readings", "Readings")
            .field(Field::number("value").sortable())
            .field(Field::boolean("taken").sortable())
            .field(Field::datetime("created_at").sortable())
    };
    walks_match(
        &ctx,
        readings,
        READINGS,
        &[
            "",
            "sort=value",
            "sort=-value",
            "sort=taken,-value",
            "sort=-created_at,taken",
        ],
    )
    .await;
}

#[tokio::test]
async fn rows_added_removed_or_changed_between_pages_dont_shift_the_others() {
    let ctx = context().await;
    for (id, price) in (1..=9).map(|n| (n, n * 10)) {
        run(
            &ctx,
            &format!(
                "INSERT INTO products (id, name, price, status) \
                 VALUES ({id}, 'p{id}', {price}, 'draft')"
            ),
        )
        .await;
    }
    let app = mounted(&ctx, sortable().per_page(3).pagination(Pagination::Cursor)).await;
    let url = format!("{PRODUCTS}?sort=price");
    let first = ok(&app, &url).await;
    assert_eq!(ids(&first), ["1", "2", "3"]);
    let next = first["cursors"]["next"].clone();

    // A row before the cursor, and the one it was made from deleted.
    run(
        &ctx,
        "INSERT INTO products (id, name, price, status) VALUES (20, 'new', 5, 'draft')",
    )
    .await;
    run(&ctx, "DELETE FROM products WHERE id = 3").await;
    let second = ok(&app, &with(&url, &next)).await;
    assert_eq!(ids(&second), ["4", "5", "6"]);

    // The row it was made from moved: the place stays where it was.
    run(&ctx, "UPDATE products SET price = 1000 WHERE id = 4").await;
    assert_eq!(ids(&ok(&app, &with(&url, &next)).await), ["5", "6", "7"]);

    // Back before the start of a page's worth gives the first page, in full.
    run(&ctx, "DELETE FROM products WHERE id IN (20, 1)").await;
    let back = ok(&app, &with(&url, &second["cursors"]["previous"])).await;
    assert_eq!(ids(&back), ["2", "5", "6"]);
    assert_eq!(back["cursors"]["previous"], json!(null));

    // Nothing left after the cursor.
    run(&ctx, "DELETE FROM products WHERE id > 2").await;
    let gone = ok(&app, &with(&url, &next)).await;
    assert_eq!(gone["rows"], json!([]));
    assert_eq!(gone["cursors"], json!({ "next": null, "previous": null }));
    assert_eq!(gone["more"], false);
}

#[tokio::test]
async fn a_cursor_of_something_else_is_refused_naming_it() {
    let ctx = context().await;
    seed(&ctx).await;
    run(&ctx, "INSERT INTO categories (id, name) VALUES (1, 'One')").await;
    let resource = sortable().per_page(3).pagination(Pagination::Cursor);
    let categories = categories_resource().has_many("products", "category_id");
    let app = mounted_beside(&ctx, resource, categories).await;
    let url = format!("{PRODUCTS}?sort=price");
    let cursor = ok(&app, &url).await["cursors"]["next"].clone();
    let cursor = cursor.as_str().unwrap();
    let mut changed = cursor.to_string();
    let at = changed.len() / 2;
    let other = if &changed[at..=at] == "A" { "B" } else { "A" };
    changed.replace_range(at..=at, other);
    let children = format!("{CATEGORIES}/1/has_many/products/category_id?sort=-price");
    for asked in [
        format!("{url}&cursor={changed}"),
        format!("{url}&cursor=nonsense"),
        format!("{url}&cursor=%C3%A9"),
        format!("{url}&cursor=AAAA"),
        format!("{url}&cursor={}", "A".repeat(20_000)),
        format!("{PRODUCTS}?sort=-price&cursor={cursor}"),
        format!("{PRODUCTS}?cursor={cursor}"),
        format!("{children}&cursor={cursor}"),
    ] {
        let (status, body) = app.get(&asked).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(body["errors"]["cursor"].is_string(), "{body}");
    }
    let (_, body) = app
        .send(
            "GET",
            &format!("{url}&cursor=x"),
            Some("admin"),
            None,
            Some("vi"),
        )
        .await;
    assert!(
        body["errors"]["cursor"]
            .as_str()
            .unwrap()
            .starts_with("Liên kết"),
        "{body}"
    );
    // An empty one is the first page.
    assert_eq!(ids(&ok(&app, &format!("{url}&cursor=")).await).len(), 3);
}

#[tokio::test]
async fn a_cursor_tells_nothing_and_opens_no_other_rows() {
    let ctx = context().await;
    for (id, status) in (1..=8).map(|n| (n, if n % 2 == 0 { "draft" } else { "published" })) {
        run(
            &ctx,
            &format!(
                "INSERT INTO products (id, name, price, status, description) \
                 VALUES ({id}, 'p{id}', 1, '{status}', 'secret-{id}')"
            ),
        )
        .await;
    }
    // Sorted by a column no field shows.
    let resource = products_resource()
        .default_sort("status")
        .per_page(2)
        .pagination(Pagination::Cursor)
        .rows(|_, pid| async move {
            if pid == "admin" {
                Rows::All
            } else {
                Condition::all()
                    .add(products::Column::Status.eq("draft"))
                    .into()
            }
        });
    let app = mounted(&ctx, resource.default_sort("description")).await;
    let first = ok(&app, PRODUCTS).await;
    let cursor = first["cursors"]["next"].as_str().unwrap();
    let held = URL_SAFE_NO_PAD.decode(cursor).unwrap();
    assert!(!String::from_utf8_lossy(&held).contains("secret"));

    // The admin's place among all rows, used by someone who sees half.
    let url = with(PRODUCTS, &first["cursors"]["next"]);
    let (status, theirs) = app.send("GET", &url, Some("staff"), None, None).await;
    assert_eq!(status, StatusCode::OK, "{theirs}");
    assert_eq!(ids(&theirs), ["4", "6"]);
    let (status, _) = app.send("GET", &url, Some("nobody"), None, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn related_lists_and_the_trash_page_by_cursor_and_the_rest_ignores_it() {
    let ctx = context().await;
    seed(&ctx).await;
    run(
        &ctx,
        "INSERT INTO categories (id, name) VALUES (1, 'One'), (2, 'Two')",
    )
    .await;
    let children = format!("{CATEGORIES}/1/has_many/products/category_id");
    walks_match(&ctx, sortable, &children, &["sort=name", "sort=-price"]).await;

    let app = mounted(
        &ctx,
        sortable()
            .per_page(3)
            .pagination(Pagination::Cursor)
            .exportable()
            .scope("drafts", "Drafts", || {
                Condition::all().add(products::Column::Status.eq("draft"))
            }),
    )
    .await;
    let (forward, back) = walk(&app, &format!("{PRODUCTS}?scope=drafts&sort=name")).await;
    assert_eq!((forward.len(), back), (7, forward.clone()));

    // What works on all matching rows takes no notice of where the page is.
    let cursor = ok(&app, PRODUCTS).await["cursors"]["next"].clone();
    assert_eq!(
        csv(&app, "?cursor=nonsense").await,
        csv(&app, "").await,
        "export"
    );
    let (_, file) = csv(&app, &format!("?cursor={}", cursor.as_str().unwrap())).await;
    assert_eq!(file.lines().count(), 15, "{file}");
}

mod notes {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "notes")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub title: String,
        pub deleted_at: Option<DateTimeWithTimeZone>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

#[tokio::test]
async fn the_trash_pages_by_cursor_too() {
    let ctx = context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    ctx.db
        .execute(&schema.create_table_from_entity(notes::Entity))
        .await
        .unwrap();
    for id in 1..=10 {
        let deleted = if id > 2 {
            "'2024-01-01 10:00:00'"
        } else {
            "NULL"
        };
        run(
            &ctx,
            &format!("INSERT INTO notes VALUES ({id}, 't{}', {deleted})", id % 3),
        )
        .await;
    }
    let notes = || {
        Resource::new::<notes::Entity, notes::ActiveModel>("notes", "Notes")
            .field(Field::text("title").sortable())
            .soft_delete("deleted_at")
    };
    walks_match(
        &ctx,
        notes,
        "/admin/api/resources/notes",
        &["trashed=1", "trashed=1&sort=-title"],
    )
    .await;
}

#[tokio::test]
async fn a_search_in_order_of_relevance_is_paged_by_number() {
    let ctx = context().await;
    seed(&ctx).await;
    let resource = Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").sortable())
        .per_page(2)
        .pagination(Pagination::Cursor)
        .search_ids(|_, _| async { Ok::<_, String>(vec![5.into(), 2.into(), 9.into()]) });
    let app = mounted(&ctx, resource).await;
    let first = ok(&app, &format!("{PRODUCTS}?q=x")).await;
    assert_eq!(ids(&first), ["5", "2"]);
    assert_eq!(first["cursors"], json!(null));
    assert_eq!(first["more"], true);
    let second = ok(&app, &format!("{PRODUCTS}?q=x&page=2")).await;
    assert_eq!(ids(&second), ["9"]);
    // A column chosen by the user is one to page by again.
    let sorted = ok(&app, &format!("{PRODUCTS}?q=x&sort=name")).await;
    assert!(sorted["cursors"]["next"].is_string(), "{sorted}");
}

#[tokio::test]
async fn the_rest_api_follows_cursors_and_takes_no_page_number() {
    let ctx = context().await;
    seed(&ctx).await;
    let resource = sortable().per_page(5).pagination(Pagination::Cursor);
    let api = RestApi::new(|_, _| async {
        Some(
            RestToken::new("admin")
                .allow("products", &[Action::Read])
                .session("verified-session"),
        )
    })
    .resource("products", &[Action::Read]);
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(resource)
        .resource(categories_resource())
        .rest_api(api)
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = App { router };
    let url = "/admin/api/v1/resources/products";
    let (forward, back) = walk(&app, url).await;
    assert_eq!(forward.len(), 14);
    assert_eq!(back, forward);
    for asked in ["page=2", "cursor=nonsense"] {
        let (status, _) = app.get(&format!("{url}?{asked}")).await;
        assert!(status.is_client_error(), "{asked}: {status}");
    }
    let (_, spec) = app.get("/admin/api/v1/openapi.json").await;
    let listed = &spec["paths"]["/resources/products"]["get"];
    assert_eq!(listed["parameters"][0]["name"], "cursor", "{spec}");
}

#[tokio::test]
async fn mount_refuses_what_cursors_cant_go_with() {
    let ctx = context().await;
    let cursors = || products_resource().pagination(Pagination::Cursor);
    let bare = |field: Field| {
        Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
            .field(field)
            .pagination(Pagination::Cursor)
    };
    for (resource, reason) in [
        (
            cursors().count_scopes(),
            "`Pagination::Cursor` lists don't `count_scopes`",
        ),
        (
            cursors().reorderable("price"),
            "`Pagination::Cursor` lists can't be reordered",
        ),
        (
            bare(
                Field::text("name")
                    .sortable()
                    .sort_by(sea_orm::sea_query::Expr::cust("1")),
            ),
            "`name` can't be sortable with `Pagination::Cursor`",
        ),
        (
            bare(
                Field::belongs_to("category_id", "categories", "name")
                    .sortable()
                    .sort_by_display(),
            ),
            "`category_id` can't be sortable with `Pagination::Cursor`",
        ),
    ] {
        let refused = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .resource(categories_resource())
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .map(|_| ())
            .unwrap_err()
            .to_string();
        assert!(refused.contains(reason), "{refused}");
    }
    // Nothing else changed for a list that only asks for its pages uncounted.
    assert!(active_admin().mount(Router::new(), &ctx).is_ok());
}
