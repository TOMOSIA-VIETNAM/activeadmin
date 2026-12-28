use activeadmin::Mount;
use activeadmin::{ActiveAdmin, DatePickerOptions, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::json;

use crate::support::{self, admin_changes, App};

pub mod bookings {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize, Deserialize)]
    #[sea_orm(rs_type = "i32", db_type = "Integer")]
    pub enum Stage {
        #[sea_orm(num_value = 1)]
        Confirmed,
        #[sea_orm(num_value = 2)]
        Cancelled,
    }

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "bookings")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub approval: Option<String>,
        pub arrival: Option<Date>,
        pub intro: Option<String>,
        pub region: Option<String>,
        pub stage: Stage,
    }

    #[derive(Clone, Copy, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub fn resource() -> Resource {
    Resource::new::<bookings::Entity, bookings::ActiveModel>("bookings", "Bookings")
        .field(Field::text("name"))
        .field(
            Field::boolean("approval")
                .true_value("approved")
                .false_value("pending")
                .nil_as_indeterminate()
                .filterable(),
        )
        .field(Field::text("intro").as_html())
        .field(
            Field::date("arrival")
                .date_format("%d/%m/%Y")
                .first_day_of_week(0)
                .picker_options(
                    DatePickerOptions::default()
                        .min_date("2026-01-01")
                        .max_date("2026-12-31")
                        .disabled_dates(&["2026-06-15"]),
                ),
        )
        .field(
            Field::select("region", &[("north", "North"), ("south", "South")])
                .blank_label("No region"),
        )
        .field(
            Field::select_enum::<bookings::Stage>("stage")
                .display_value()
                .filterable()
                .default("1"),
        )
        .exportable()
}

const BASE: &str = "/admin/api/resources/bookings";

#[tokio::test]
async fn configured_options_reach_storage_exports_and_history() {
    let ctx = support::context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(bookings::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .locales(&["en", "vi"])
            .resource(resource())
            .resource(
                Resource::new::<bookings::Entity, bookings::ActiveModel>(
                    "strict_bookings",
                    "Strict bookings",
                )
                .field(Field::select("region", &[("north", "North")]).include_blank(false)),
            )
            .history::<admin_changes::Entity, admin_changes::ActiveModel>()
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (code, row) = app
        .post(
            BASE,
            json!({
                "name":"One", "arrival":"2026-06-10", "approval":true,
                "intro":"<strong>Hello</strong><iframe>Discard</iframe>", "stage":"1"
            }),
        )
        .await;
    assert_eq!(code, StatusCode::CREATED, "{row}");
    assert_eq!(row["approval"], true);
    assert_eq!(row["stage"], "1");
    let html = row["intro"].as_str().unwrap();
    assert!(
        html.contains("<strong>Hello</strong>") && !html.contains("<iframe"),
        "{html}"
    );
    let id = row["id"].as_i64().unwrap();
    let url = format!("{BASE}/{id}");
    use sea_orm::EntityTrait;
    let stored = bookings::Entity::find_by_id(id)
        .one(&ctx.db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.approval.as_deref(), Some("approved"));
    assert_eq!(stored.stage, bookings::Stage::Confirmed);
    let (code, partial) = app.patch(&url, json!({"name":"Renamed"})).await;
    assert_eq!(code, StatusCode::OK, "{partial}");
    assert_eq!(partial["stage"], "1");
    let (code, filtered) = app.get(&format!("{BASE}?f.approval=true&f.stage=1")).await;
    assert_eq!(code, StatusCode::OK, "{filtered}");
    assert_eq!(filtered["total"], 1);
    for (key, invalid) in [
        ("arrival", json!("2026-06-15")),
        ("arrival", json!("2027-01-01")),
        ("stage", json!("99")),
        ("approval", json!("unknown")),
    ] {
        let (code, error) = app
            .send(
                "PATCH",
                &url,
                Some("admin"),
                Some(json!({(key):invalid})),
                Some("vi"),
            )
            .await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert!(error["errors"][key].is_string(), "{error}");
    }
    let (code, row) = app
        .patch(&url, json!({"approval":false,"region":null,"stage":"2"}))
        .await;
    assert_eq!(code, StatusCode::OK, "{row}");
    assert_eq!(row["approval"], false);
    assert_eq!(row["stage"], "2");
    let (_, history) = app.get(&format!("{url}/history")).await;
    assert_eq!(history[0]["changes"]["approval"], json!([true, false]));
    assert_eq!(history[0]["changes"]["stage"], json!(["1", "2"]));
    let (_, csv) = support::page(&app, &format!("{BASE}/export")).await;
    assert!(
        csv.contains("10/06/2026") && csv.contains("Hello") && !csv.contains("<strong>"),
        "{csv}"
    );
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(
        meta["resources"][0]["fields"][3]["date_picker"]["first_day_of_week"],
        0
    );
    assert_eq!(
        meta["resources"][0]["fields"][4]["select_blank_label"],
        "No region"
    );
    assert_eq!(
        meta["resources"][0]["fields"][5]["options"][0]["label"],
        "Confirmed"
    );
    let (code, blank) = app
        .patch(
            &format!("/admin/api/resources/strict_bookings/{id}"),
            json!({"region": null}),
        )
        .await;
    assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{blank}");
    assert!(blank["errors"]["region"].is_string());
}

#[tokio::test]
async fn mount_refuses_options_on_incompatible_fields() {
    let ctx = support::context().await;
    for field in [
        Field::text("name").nil_as_indeterminate(),
        Field::text("name").date_format("%d/%m/%Y"),
        Field::boolean("approval").true_value("yes").false_value(0),
        Field::date("arrival").first_day_of_week(7),
        Field::date("arrival").picker_options(DatePickerOptions::default().min_date("2026-02-30")),
        Field::date("arrival").date_format("%B"),
        Field::number("stage").as_html(),
        Field::select("region", &[("n", "North")])
            .required()
            .blank_label("None"),
        Field::select_enum::<bookings::Stage>("name"),
    ] {
        let resource =
            Resource::new::<bookings::Entity, bookings::ActiveModel>("bookings", "Bookings")
                .field(field);
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(mounted.is_err(), "{mounted:?}");
    }
}
