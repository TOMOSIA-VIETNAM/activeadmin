use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, Resource};
use axum::{http::StatusCode, Router};
use loco_rs::app::AppContext;
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, products, App, PRODUCTS};

const CARS: &str = "/admin/api/resources/cars";
const BIKES: &str = "/admin/api/resources/bikes";
const DELIVERIES: &str = "/admin/api/resources/deliveries";

mod deliveries {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "deliveries")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub product_id: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn product(name: &str, label: &str) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>(name, label)
        .field(Field::text("name").searchable())
        .field(Field::number("price"))
        .title("name")
}

fn setup() -> ActiveAdmin {
    ActiveAdmin::new("Fleet")
        .open_by_default()
        .locales(&["en", "vi"])
        .authorize(|_, _| async { true })
        .resource(product("products", "Products").field(Field::text("status")))
        .resource(
            product("cars", "Cars")
                .discriminator("status", "car")
                .field(Field::text("status").readonly())
                .rows(|_, pid| async move {
                    if pid == "admin" {
                        activeadmin::Rows::All
                    } else {
                        Condition::all()
                            .add(products::Column::Name.ne("Private car"))
                            .into()
                    }
                })
                .before_save(|mut save| async move {
                    if save.is_new() {
                        assert_eq!(save.values["status"], "car");
                    }
                    if save
                        .values
                        .get("name")
                        .is_some_and(|name| name == "Move type")
                    {
                        save.values.insert("status".into(), "bike".into());
                    }
                    Ok(save)
                }),
        )
        .resource(
            product("bikes", "Bikes")
                .discriminator("status", "bike")
                .authorize(|_, pid, _| async move { pid == "admin" }),
        )
        .resource(
            Resource::new::<deliveries::Entity, deliveries::ActiveModel>(
                "deliveries",
                "Deliveries",
            )
            .field(Field::text("name"))
            .field(Field::belongs_to("product_id", "products", "name")),
        )
}

async fn fixture() -> AppContext {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(deliveries::Entity))
        .await
        .unwrap();
    ctx
}

#[tokio::test]
async fn writes_stamp_the_type_and_row_scope_keeps_types_separate() {
    let ctx = fixture().await;
    let app = App {
        router: setup().mount(Router::new(), &ctx).unwrap(),
    };
    let (status, car) = app.post(CARS, json!({"name":"Road car","price":10})).await;
    assert_eq!(status, StatusCode::CREATED, "{car}");
    assert_eq!(car["status"], "car");
    let (status, bike) = app.post(BIKES, json!({"name":"Bike","price":3})).await;
    assert_eq!(status, StatusCode::CREATED, "{bike}");
    let (_, full) = app.get(&format!("{PRODUCTS}/{}", bike["id"])).await;
    assert_eq!(full["status"], "bike");

    let (status, list) = app.get(CARS).await;
    assert_eq!(status, StatusCode::OK);
    let rows = list["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], car["id"]);
    let wrong_type = format!("{CARS}/{}", bike["id"]);
    assert_eq!(app.get(&wrong_type).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        app.patch(&wrong_type, json!({"name":"Changed"})).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(app.delete(&wrong_type).await.0, StatusCode::NOT_FOUND);

    let (status, issue) = app
        .send(
            "POST",
            CARS,
            Some("admin"),
            Some(json!({"name":"Wrong kind","price":10,"status":"bike"})),
            Some("vi"),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(issue["errors"]["status"]
        .as_str()
        .unwrap()
        .contains("tự gán"));
    let path = format!("{CARS}/{}", car["id"]);
    for change in [json!({"status":"bike"}), json!({"name":"Move type"})] {
        let (status, issues) = app.patch(&path, change).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(issues["errors"]["status"]
            .as_str()
            .unwrap()
            .contains("record type"));
    }
    let (status, unchanged) = app.get(&path).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unchanged["name"], "Road car");
    assert_eq!(unchanged["status"], "car");
}

#[tokio::test]
async fn record_links_select_only_a_readable_type_within_the_viewers_rows() {
    let ctx = fixture().await;
    let app = App {
        router: setup().mount(Router::new(), &ctx).unwrap(),
    };
    for (source, name, extra, admin_type, staff_type) in [
        (CARS, "Road car", json!({}), Some("cars"), Some("cars")),
        (CARS, "Private car", json!({}), Some("cars"), None),
        (BIKES, "Bike", json!({}), Some("bikes"), None),
        (PRODUCTS, "Boat", json!({"status":"boat"}), None, None),
    ] {
        let mut form = json!({"name":name,"price":10});
        form.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let (status, item) = app.post(source, form).await;
        assert_eq!(status, StatusCode::CREATED, "{item}");
        let (status, delivery) = app
            .post(DELIVERIES, json!({"name":name,"product_id":item["id"]}))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{delivery}");
        for (user, target) in [("admin", admin_type), ("staff", staff_type)] {
            let (status, row) = app
                .send(
                    "GET",
                    &format!("{DELIVERIES}/{}", delivery["id"]),
                    Some(user),
                    None,
                    None,
                )
                .await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(row["_labels"]["product_id"], name);
            assert_eq!(
                row["_association_resources"]["product_id"][item["id"].to_string()].as_str(),
                target
            );
            let (status, list) = app.send("GET", PRODUCTS, Some(user), None, None).await;
            assert_eq!(status, StatusCode::OK);
            let listed = list["rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["id"] == item["id"])
                .unwrap();
            assert_eq!(listed["_record_resource"].as_str(), target);
            let (_, search) = app
                .send(
                    "GET",
                    &format!("/admin/api/search?q=%23{}", item["id"]),
                    Some(user),
                    None,
                    None,
                )
                .await;
            let products = search
                .as_array()
                .unwrap()
                .iter()
                .find(|group| group["resource"] == "products")
                .unwrap();
            let hit = products["results"]
                .as_array()
                .unwrap()
                .iter()
                .find(|hit| hit["id"] == item["id"])
                .unwrap();
            assert_eq!(hit.get("resource").and_then(Value::as_str), target);
        }
    }
}

#[tokio::test]
async fn bad_discriminator_declarations_fail_at_mount() {
    let ctx = fixture().await;
    for (panel, message) in [
        (
            ActiveAdmin::new("Fleet")
                .open_by_default()
                .resource(product("cars", "Cars").discriminator("price", "car")),
            "needs a text column",
        ),
        (
            ActiveAdmin::new("Fleet")
                .open_by_default()
                .resource(product("cars", "Cars").discriminator("status", " ")),
            "invalid discriminator value",
        ),
        (
            ActiveAdmin::new("Fleet").open_by_default().resource(
                product("cars", "Cars")
                    .field(Field::text("status"))
                    .discriminator("status", "car"),
            ),
            "is assigned by the resource",
        ),
        (
            ActiveAdmin::new("Fleet")
                .open_by_default()
                .resource(product("cars", "Cars").discriminator("status", "car"))
                .resource(product("other_cars", "Other cars").discriminator("status", "car")),
            "already used",
        ),
        (
            ActiveAdmin::new("Fleet")
                .open_by_default()
                .resource(product("cars", "Cars").discriminator("status", "car"))
                .resource(product("other", "Other").discriminator("description", "other")),
            "same discriminator column",
        ),
    ] {
        let result = panel.mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(message)),
            "{result:?}"
        );
    }
}

#[test]
fn discovery_leaves_the_discriminator_to_the_resource() {
    let cars = product("cars", "Cars")
        .discriminator("status", "car")
        .discover(activeadmin::Discover::all());
    let admin = ActiveAdmin::new("Fleet").open_by_default().resource(cars);
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let ctx = context().await;
        let _router = admin.mount(Router::new(), &ctx).unwrap();
    });
}
