use activeadmin::Mount;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use activeadmin::{ActiveAdmin, Card, Field, Resource, Rows, Tenant};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ColumnTrait, Condition, EntityTrait, PaginatorTrait, QueryOrder};
use serde_json::json;

use crate::support::{categories, categories_resource, context, item, products, App};

const TENANTS: &str = "/admin/api/tenants";

pub(super) async fn active_admin(south_member: Arc<AtomicBool>) -> ActiveAdmin {
    ActiveAdmin::new("Shops")
        .open_by_default()
        .locales(&["en", "vi"])
        .tenants(
            [
                Tenant::new(
                    "north",
                    "North shop",
                    activeadmin::context_of(&tenant_context().await),
                ),
                Tenant::new(
                    "south",
                    "South shop",
                    activeadmin::context_of(&tenant_context().await),
                ),
            ],
            move |identity, pid| {
                let south_member = south_member.clone();
                async move {
                    // Membership uses the identity database, which has a row
                    // that is absent from both tenant databases.
                    let known = categories::Entity::find_by_id(1)
                        .one(&identity.db)
                        .await
                        .unwrap();
                    if known.is_none() {
                        return vec![];
                    }
                    let north = "north".to_string();
                    match pid.as_str() {
                        "admin" if south_member.load(Ordering::Relaxed) => {
                            vec![north, "south".into()]
                        }
                        "admin" | "staff" => vec![north],
                        _ => vec![],
                    }
                }
            },
        )
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::text("name").searchable())
                .field(Field::number("price"))
                .field(Field::text("status"))
                .field(Field::rich_text("description").pictures())
                .tenant_rows(|_, _, key| async move {
                    if key == "north" {
                        Condition::all()
                            .add(products::Column::Name.ne("Hidden"))
                            .into()
                    } else {
                        Rows::All
                    }
                }),
        )
        .resource(categories_resource())
        .card(
            Card::value("products", "First product", |ctx| async move {
                let first = products::Entity::find()
                    .order_by_asc(products::Column::Id)
                    .one(&ctx.db)
                    .await
                    .map_err(|error| error.to_string())?;
                Ok(first.map(|p| p.name).unwrap_or_default())
            })
            .cache_for(Duration::from_secs(300)),
        )
        .authorize(|_, _| async { true })
}

async fn tenant_context() -> AppContext {
    use loco_rs::storage::{drivers::mem, Storage};

    let mut ctx = context().await;
    ctx.storage = Storage::single(mem::new()).into();
    // The JWT accepted by the mount context must not need a tenant JWT key.
    ctx.config.auth = None;
    ctx
}

pub(super) async fn identity() -> AppContext {
    let ctx = context().await;
    categories::Entity::insert(categories::ActiveModel {
        name: sea_orm::Set("Identity marker".into()),
        ..Default::default()
    })
    .exec(&ctx.db)
    .await
    .unwrap();
    ctx
}

#[tokio::test]
async fn tenant_routes_keep_data_and_caches_separate_and_recheck_membership() {
    let ctx = identity().await;
    let south_member = Arc::new(AtomicBool::new(true));
    let app = App {
        router: active_admin(south_member.clone())
            .await
            .mount(Router::new(), &ctx)
            .unwrap(),
    };

    let (_, catalog) = app.get(TENANTS).await;
    assert_eq!(
        catalog["tenants"],
        json!([
            {"key":"north","label":"North shop"},
            {"key":"south","label":"South shop"},
        ])
    );
    let (_, catalog) = app.staff("GET", TENANTS, None).await;
    assert_eq!(
        catalog["tenants"],
        json!([{"key":"north","label":"North shop"}])
    );
    let (_, catalog) = app.send("GET", TENANTS, Some("none"), None, None).await;
    assert_eq!(catalog["tenants"], json!([]));
    assert_eq!(
        app.get("/admin/api/resources/products").await.0,
        StatusCode::NOT_FOUND
    );

    for (key, name) in [("north", "North apple"), ("south", "South apple")] {
        let root = format!("{TENANTS}/{key}");
        let products = format!("{root}/resources/products");
        let (status, created) = app.post(&products, item(name, "draft")).await;
        assert_eq!(status, StatusCode::CREATED, "{created}");
        assert_eq!(created["id"], 1);
        assert_eq!(app.get(&format!("{root}/meta")).await.0, StatusCode::OK);
        let (_, listed) = app.get(&products).await;
        assert_eq!(listed["rows"][0]["name"], name);
        let (_, shown) = app.get(&format!("{products}/1")).await;
        assert_eq!(shown["name"], name);
        let (_, dashboard) = app.get(&format!("{root}/dashboard")).await;
        assert_eq!(dashboard["cards"][0]["data"]["value"], name);
        let (_, search) = app.get(&format!("{root}/search?q=apple")).await;
        assert_eq!(search[0]["results"][0]["title"], name);
    }
    assert_eq!(products::Entity::find().count(&ctx.db).await.unwrap(), 0);

    let north = format!("{TENANTS}/north/resources/products");
    let south = format!("{TENANTS}/south/resources/products");
    assert_eq!(
        app.post(&north, item("Hidden", "draft")).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        app.post(&south, item("Hidden", "draft")).await.0,
        StatusCode::CREATED
    );
    assert_eq!(
        app.staff("GET", &south, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.send("GET", &north, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.get(&format!("{TENANTS}/missing/resources/products"))
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    south_member.store(false, Ordering::Relaxed);
    assert_eq!(app.get(&south).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        app.post(&south, item("Denied", "draft")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get(&format!("{TENANTS}/south/dashboard")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(app.get(&north).await.0, StatusCode::OK);

    for (code, label) in [("en", "Tenant"), ("vi", "Không gian làm việc")] {
        let (_, locale) = app
            .send("GET", "/admin/api/locale", None, None, Some(code))
            .await;
        assert_eq!(locale["tenancy"], true);
        assert_eq!(locale["messages"]["app.tenant"], label);
    }
}

#[tokio::test]
async fn public_rich_text_pictures_keep_their_tenant_storage() {
    let ctx = identity().await;
    let app = App {
        router: active_admin(Arc::new(AtomicBool::new(true)))
            .await
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let png = b"\x89PNG\r\n\x1a\nfixture";
    let upload =
        format!("{TENANTS}/north/resources/products/uploads/description?filename=photo.png");
    let (status, _, body) = app.raw("POST", &upload, "admin", png.to_vec()).await;
    assert_eq!(status, StatusCode::CREATED);
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let path = body["path"].as_str().unwrap();
    assert!(path.starts_with("/admin/pictures/north/"));
    let (status, _, bytes) = app.raw("GET", path, "admin", Vec::new()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bytes, png);
    assert_eq!(
        app.get(&path.replacen("/north/", "/south/", 1)).await.0,
        StatusCode::NOT_FOUND
    );
    let mut record = item("Photo", "draft");
    record["description"] = format!(r#"<img src="{path}" alt="Sample">"#).into();
    let (status, record) = app
        .post(&format!("{TENANTS}/north/resources/products"), record)
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(record["description"].as_str().unwrap().contains(path));
}

#[tokio::test]
async fn rejects_invalid_tenant_declarations_when_mounted() {
    let ctx = context().await;
    for (tenants, reason) in [
        (vec![], "at least one tenant"),
        (
            vec![Tenant::new(
                "a/b",
                "Shop",
                activeadmin::context_of(&ctx.clone()),
            )],
            "needs a key",
        ),
        (
            vec![Tenant::new(
                "shop",
                " ",
                activeadmin::context_of(&ctx.clone()),
            )],
            "and a label",
        ),
        (
            vec![
                Tenant::new("shop", "First", activeadmin::context_of(&ctx.clone())),
                Tenant::new("shop", "Second", activeadmin::context_of(&ctx.clone())),
            ],
            "declared twice",
        ),
    ] {
        let result = ActiveAdmin::new("Shops")
            .open_by_default()
            .tenants(tenants, |_, _| async { vec![] })
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(reason)),
            "{result:?}"
        );
    }
    let result = ActiveAdmin::new("Shops")
        .open_by_default()
        .resource(categories_resource().tenant_rows(|_, _, _| async { Rows::All }))
        .mount(Router::new(), &ctx);
    assert!(matches!(&result, Err(error) if error.to_string().contains("ActiveAdmin::tenants")));
}
