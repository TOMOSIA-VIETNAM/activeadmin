//! Putting a panel together from parts: `with`, policies, plugins that change
//! resources, add routes and bring their own words.

use activeadmin::Mount;
use activeadmin::{
    Action, ActiveAdmin, AdminResource, Card, Context, CustomAction, Field, Part, Plugin, Policy,
    Resource, Rows, Tenant,
};
use axum::{
    http::{header, HeaderMap, Method, StatusCode},
    routing::{get, post},
    Extension, Json, Router,
};
use sea_orm::{ColumnTrait, Condition};
use serde_json::{json, Value};

use crate::support::{
    categories, categories_resource, context, names, products, products_resource, App,
};

const PRODUCTS: &str = "/admin/api/resources/products";

async fn mounted(panel: ActiveAdmin) -> App {
    App {
        router: panel.mount(Router::new(), &context().await).unwrap(),
    }
}

async fn refused(panel: ActiveAdmin) -> String {
    let result = panel.mount(Router::new(), &context().await);
    result.expect_err("mounted").to_string()
}

fn everyone(title: &str) -> ActiveAdmin {
    ActiveAdmin::new(title)
        .open_by_default()
        .authorize(|_, _| async { true })
}

/// Settings named once, as a concern.
fn named(resource: Resource) -> Resource {
    resource
        .title("name")
        .field(Field::text("name").searchable())
}

/// A part with settings of its own.
struct Priced {
    sortable: bool,
}

impl Part<Resource> for Priced {
    fn attach(self, to: Resource) -> Resource {
        let price = Field::number("price");
        to.field(if self.sortable {
            price.sortable()
        } else {
            price
        })
    }
}

fn bare(name: &str) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>(name, "Products").with(drafted)
}

/// The column has no default.
fn drafted(resource: Resource) -> Resource {
    resource.before_save(|mut product| async move {
        product.set("status", "draft");
        Ok(product)
    })
}

#[tokio::test]
async fn parts_of_every_shape_attach_in_order() {
    let hint = |field: Field| field.sortable();
    let products = bare("products")
        .with(named)
        .with(Priced { sortable: true })
        .with(CustomAction::new("touch", "Touch", |_, _| async {
            Ok("Done".into())
        }))
        .with(None::<Field>);
    let categories =
        Resource::new::<categories::Entity, categories::ActiveModel>("categories", "Categories")
            .with(vec![Field::text("name").with(hint)]);
    let app = mounted(everyone("Shop").with((
        products,
        categories,
        Card::value("many", "Many", |_| async { Ok(3) }),
    )))
    .await;
    let (_, meta) = app.get("/admin/api/meta").await;
    let resource = &meta["resources"][0];
    let keys: Vec<_> = resource["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["name", "price"]);
    assert_eq!(resource["fields"][1]["sortable"], true);
    assert_eq!(resource["actions"][0]["key"], "touch");
    assert_eq!(meta["resources"][1]["fields"][0]["sortable"], true);
}

struct Products;

impl AdminResource for Products {
    type Entity = products::Entity;
    type ActiveModel = products::ActiveModel;
    const NAME: &'static str = "goods";
    const LABEL: &'static str = "Goods";

    fn fields() -> Vec<Field> {
        vec![Field::text("name"), Field::number("price")]
    }

    fn configure(resource: Resource) -> Resource {
        resource.title("name").with(drafted)
    }
}

#[tokio::test]
async fn a_resource_can_be_a_type() {
    let app = mounted(everyone("Shop").with(Products::resource())).await;
    let made = app
        .post(
            "/admin/api/resources/goods",
            json!({ "name": "Mug", "price": 5 }),
        )
        .await;
    assert_eq!(made.0, StatusCode::CREATED, "{}", made.1);
}

struct Clerk;

impl Policy for Clerk {
    const FIELDS: &'static [&'static str] = &["price", "name"];

    async fn allows(&self, _: &Context, pid: &str, action: Action) -> bool {
        pid == "admin" || action != Action::Delete
    }

    async fn allows_record(&self, _: &Context, pid: &str, action: Action, record: &Value) -> bool {
        pid == "admin" || action != Action::Update || record["name"] != "Locked"
    }

    async fn rows(&self, _: &Context, pid: &str) -> Rows {
        if pid == "admin" {
            return Rows::All;
        }
        Condition::all()
            .add(products::Column::Name.ne("Secret"))
            .into()
    }

    async fn sees_field(&self, _: &Context, pid: &str, field: &str) -> bool {
        pid == "admin" || field != "price"
    }

    async fn edits_field(&self, _: &Context, pid: &str, field: &str) -> bool {
        pid == "admin" || field != "name" || pid == "editor"
    }
}

#[tokio::test]
async fn a_policy_decides_everything_at_once() {
    let products = bare("products")
        .title("name")
        .policy(Clerk)
        .with((Field::text("name"), Field::number("price")));
    let app = mounted(everyone("Shop").with(products)).await;
    for name in ["Open", "Locked", "Secret"] {
        app.post(PRODUCTS, json!({ "name": name, "price": 7 }))
            .await;
    }
    let (_, all) = app.get(PRODUCTS).await;
    assert_eq!(all["rows"].as_array().unwrap().len(), 3);

    let (_, theirs) = app.staff("GET", PRODUCTS, None).await;
    let mut seen = names(&theirs);
    seen.sort_unstable();
    assert_eq!(seen, ["Locked", "Open"]);
    assert!(theirs["rows"][0].get("price").is_none(), "{theirs}");

    let at = |name: &str| {
        let row = all["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == name)
            .unwrap();
        format!("{PRODUCTS}/{}", row["id"])
    };
    assert_eq!(
        app.staff("DELETE", &at("Open"), None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.staff("GET", &at("Secret"), None).await.0,
        StatusCode::NOT_FOUND
    );
    let changed = json!({ "name": "Mine" });
    let editor = |url: String, body: Value| {
        let app = &app;
        async move {
            app.send("PATCH", &url, Some("editor"), Some(body), None)
                .await
        }
    };
    assert_eq!(
        editor(at("Locked"), changed.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(editor(at("Open"), changed.clone()).await.0, StatusCode::OK);
    // Read-only to this one: what is sent is left out.
    app.staff("PATCH", &at("Open"), Some(json!({ "name": "Theirs" })))
        .await;
    assert_eq!(app.get(&at("Open")).await.1["name"], "Mine");
}

#[tokio::test]
async fn a_policy_only_narrows_what_closures_allow() {
    struct Generous;
    impl Policy for Generous {
        async fn allows(&self, _: &Context, _: &str, _: Action) -> bool {
            true
        }
    }
    for products in [
        products_resource()
            .authorize(|_, pid, _| async move { pid == "admin" })
            .policy(Generous),
        products_resource()
            .policy(Generous)
            .authorize(|_, pid, _| async move { pid == "admin" }),
    ] {
        let app = mounted(everyone("Shop").with(products).with(categories_resource())).await;
        assert_eq!(app.get(PRODUCTS).await.0, StatusCode::OK);
        assert_eq!(
            app.staff("GET", PRODUCTS, None).await.0,
            StatusCode::FORBIDDEN
        );
    }
}

#[tokio::test]
async fn a_policy_that_names_a_missing_field_is_refused() {
    let products = bare("products").field(Field::text("name")).policy(Clerk);
    let error = refused(everyone("Shop").with(products)).await;
    assert!(error.contains("`price`"), "{error}");
}

/// A condition can't reach a source that isn't a table: nothing is shown,
/// rather than everything.
#[tokio::test]
async fn a_policy_with_a_condition_shows_nothing_of_a_custom_source() {
    use activeadmin::SourceColumn;
    use sea_orm::ColumnType;
    let people = Resource::array(
        "people",
        "People",
        [
            ("id", ColumnType::BigInteger),
            ("name", ColumnType::Text),
            ("price", ColumnType::BigInteger),
        ]
        .map(|(name, kind)| SourceColumn {
            name: name.into(),
            kind,
            nullable: false,
        })
        .into(),
        vec![json!({ "id": 1, "name": "Ada", "price": 1 })],
    )
    .with((Field::text("name"), Field::number("price")))
    .policy(Clerk);
    let app = mounted(everyone("Shop").with(people)).await;
    let url = "/admin/api/resources/people";
    assert_eq!(names(&app.get(url).await.1), ["Ada"]);
    let (status, theirs) = app.staff("GET", url, None).await;
    assert_eq!(status, StatusCode::OK, "{theirs}");
    assert!(names(&theirs).is_empty(), "{theirs}");
    assert_eq!(
        app.staff("GET", &format!("{url}/1"), None).await.0,
        StatusCode::NOT_FOUND
    );
}

struct Reports;

async fn whoami(Extension(ctx): Extension<Context>) -> Json<Value> {
    let request = ctx.request().unwrap();
    Json(json!({
        "pid": request.user_pid,
        "tenant": request.tenant,
        "text": ctx.t("reports.ready"),
        "count": ctx.t_with("reports.count", &[("count", "2")]),
        "missing": ctx.t("reports.nowhere"),
    }))
}

impl Plugin for Reports {
    fn name(&self) -> &str {
        "reports"
    }

    fn register(&self, panel: ActiveAdmin) -> ActiveAdmin {
        panel
            .routes(
                "reports",
                Router::new()
                    .route("/me", get(whoami))
                    .route("/run", post(whoami)),
            )
            .translations(
                "en",
                "reports:\n  ready: Ready\n  count: \"%{count} reports\"\n  mine: From the plugin",
            )
            .translations(
                "vi",
                "reports:\n  ready: Sẵn sàng\n  count: \"%{count} báo cáo\"",
            )
            .map_resource("products", |products| {
                products
                    .field(Field::number("price"))
                    .authorize(|_, _, action| async move { action != Action::Delete })
            })
    }
}

fn reporting() -> ActiveAdmin {
    active_admin_without_price()
        .locales(&["en", "vi"])
        .plugin(Reports)
}

fn active_admin_without_price() -> ActiveAdmin {
    ActiveAdmin::new("Shop")
        .open_by_default()
        .authorize(|_, pid| async move { pid == "admin" })
        .with(bare("products").with(named))
}

#[tokio::test]
async fn a_plugins_routes_are_only_for_those_let_into_the_panel() {
    let app = mounted(reporting()).await;
    let url = "/admin/api/x/reports/me";
    let (status, body) = app.get(url).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["pid"], "admin");
    assert_eq!(body["text"], "Ready");
    assert_eq!(body["count"], "2 reports");
    assert_eq!(body["missing"], "reports.nowhere");
    let (_, body) = app.send("GET", url, Some("admin"), None, Some("vi")).await;
    assert_eq!(body["text"], "Sẵn sàng");
    for path in ["me", "nothing"] {
        let url = format!("/admin/api/x/reports/{path}");
        assert_eq!(
            app.send("GET", &url, None, None, None).await.0,
            StatusCode::UNAUTHORIZED,
            "{url}"
        );
        assert_eq!(
            app.staff("GET", &url, None).await.0,
            StatusCode::FORBIDDEN,
            "{url}"
        );
    }
    assert_eq!(
        app.get("/admin/api/x/reports/nothing").await.0,
        StatusCode::NOT_FOUND
    );
}

/// A page elsewhere can make the browser send the cookie, not the header.
#[tokio::test]
async fn a_plugins_routes_refuse_what_another_site_sends() {
    use tower::ServiceExt;
    let panel = reporting()
        .authenticate(|_: Context, headers: HeaderMap| async move {
            headers
                .contains_key(header::COOKIE)
                .then(|| "admin".to_string())
        })
        .auth_paths("/in", "/out");
    let app = mounted(panel).await;
    let send = |marked: bool| {
        let mut request = axum::http::Request::builder()
            .method(Method::POST)
            .uri("/admin/api/x/reports/run")
            .header(header::COOKIE, "session=1");
        if marked {
            request = request.header("x-activeadmin-request", "1");
        }
        app.router
            .clone()
            .oneshot(request.body(axum::body::Body::empty()).unwrap())
    };
    assert_eq!(send(false).await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(send(true).await.unwrap().status(), StatusCode::OK);
}

#[tokio::test]
async fn a_plugins_routes_keep_to_the_users_tenants() {
    let tenant = |key: &'static str| async move {
        let app = context().await;
        Tenant::new(key, key, activeadmin::context_of(&app))
    };
    let panel = reporting().tenants(
        [tenant("north").await, tenant("south").await],
        |_, _| async { vec!["north".to_string()] },
    );
    let app = mounted(panel).await;
    let (status, body) = app.get("/admin/api/tenants/north/x/reports/me").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["tenant"], "north");
    let (status, _) = app.get("/admin/api/tenants/south/x/reports/me").await;
    assert!(status.is_client_error(), "{status}");
    assert_eq!(
        app.get("/admin/api/x/reports/me").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn a_plugin_changes_the_apps_resource_whichever_comes_first() {
    let after = ActiveAdmin::new("Shop")
        .open_by_default()
        .authorize(|_, _| async { true })
        .plugin(Reports)
        .with(bare("products").with(named));
    for panel in [reporting(), after] {
        let app = mounted(panel).await;
        let (status, made) = app
            .post(PRODUCTS, json!({ "name": "Mug", "price": 3 }))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        let (status, _) = app.delete(&format!("{PRODUCTS}/{}", made["id"])).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn what_two_parts_both_add_is_refused_by_name() {
    let twice = active_admin_without_price().map_resource("products", named);
    assert!(refused(twice).await.contains("field `name` is added twice"));
    let missing = active_admin_without_price().map_resource("orders", |r| r);
    assert!(refused(missing).await.contains("`orders`"));
    let routes = reporting().routes("reports", Router::new());
    assert!(refused(routes).await.contains("reports"));
    let key = active_admin_without_price().routes("../meta", Router::new());
    assert!(refused(key).await.contains("../meta"));
}

#[tokio::test]
async fn one_field_may_be_declared_for_the_list_and_again_for_the_form() {
    let products = bare("products")
        .field(Field::text("name").hide_on_form().hide_on_show())
        .field(Field::textarea("name").hide_on_index().hide_on_show());
    mounted(everyone("Shop").with(products)).await;
}

#[tokio::test]
async fn the_apps_words_win_over_a_plugins_and_its_files_over_both() {
    let folder = std::env::temp_dir().join(format!("activeadmin-words-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("en.yml"), "actions:\n  new: From a file").unwrap();
    // Said before the plugin, and still the app's.
    let panel = active_admin_without_price()
        .translations(
            "en",
            "reports:\n  ready: From the app\nactions:\n  new: From the app\n  edit: From the app",
        )
        .plugin(Reports)
        .locales_path(&folder);
    let app = mounted(panel).await;
    let (_, body) = app.get("/admin/api/x/reports/me").await;
    assert_eq!(body["text"], "From the app");
    let (_, locale) = app.get("/admin/api/locale").await;
    let text = locale.to_string();
    assert!(text.contains("From a file"), "{text}");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[tokio::test]
async fn a_language_can_come_from_code_alone() {
    let french = || {
        everyone("Boutique")
            .with(bare("products").with(named))
            .locale("fr")
    };
    assert!(refused(french()).await.contains("fr"));
    mounted(french().translations("fr", "actions:\n  new: Nouveau")).await;
    let error = refused(french().translations("fr", "actions: [")).await;
    assert!(error.contains("`translations` for `fr`"), "{error}");
}

/// What `docs/parts.md` shows, kept compiling.
#[tokio::test]
async fn the_documented_part_with_its_own_settings_mounts() {
    struct Money {
        currency: &'static str,
    }
    impl Part<Resource> for Money {
        fn attach(self, to: Resource) -> Resource {
            to.field(Field::money("price").currency(self.currency))
        }
    }
    let products = bare("products").with(named).with(Money { currency: "USD" });
    let app = mounted(everyone("Shop").with(products)).await;
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(meta["resources"][0]["fields"][1]["key"], "price");
}

#[tokio::test]
async fn an_action_answers_in_the_users_language() {
    let products = bare("products")
        .with(Field::number("price"))
        .with(named)
        .with(CustomAction::new("count", "Count", |ctx, ids| async move {
            Ok(ctx.t_with("products.counted", &[("count", &ids.len().to_string())]))
        }));
    let panel = everyone("Shop")
        .locales(&["en", "vi"])
        .translations("en", "products:\n  counted: \"Counted %{count}\"")
        .translations("vi", "products:\n  counted: \"Đã đếm %{count}\"")
        .with(products);
    let app = mounted(panel).await;
    let (_, made) = app
        .post(PRODUCTS, json!({ "name": "Mug", "price": 1 }))
        .await;
    let url = format!("{PRODUCTS}/actions/count");
    let body = json!({ "ids": [made["id"]] });
    let (status, said) = app
        .send("POST", &url, Some("admin"), Some(body), Some("vi"))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(said.to_string().contains("Đã đếm 1"), "{said}");
}
