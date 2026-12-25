//! Amounts of money.

use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomAction, Field, Resource};
use axum::{http::StatusCode, Router};
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, names, App};

const ORDERS: &str = "/admin/api/resources/orders";

mod orders {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "orders")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        pub total: i64,
        pub currency: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn currencies() -> Field {
    Field::select("currency", &[("VND", "Dong"), ("USD", "US dollar")])
}

fn orders_resource(total: Field) -> Resource {
    Resource::new::<orders::Entity, orders::ActiveModel>("orders", "Orders")
        .field(Field::text("name"))
        .field(total)
        .field(currencies())
        .exportable()
}

async fn app(total: Field) -> App {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(orders::Entity);
    ctx.db.execute(&table).await.unwrap();
    let router = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(orders_resource(total))
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .unwrap();
    App { router }
}

fn order(name: &str, total: Value, currency: &str) -> Value {
    json!({ "name": name, "total": total, "currency": currency })
}

#[tokio::test]
async fn an_amount_is_a_whole_number_of_the_smallest_unit() {
    let app = app(Field::money("total").currency_in("currency").min(0)).await;
    let (status, row) = app.post(ORDERS, order("A", json!("1250"), "USD")).await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    assert_eq!(row["total"], 1250);
    for bad in [json!(12.5), json!("12.50"), json!("ten"), json!(-1)] {
        let (status, body) = app.post(ORDERS, order("B", bad.clone(), "USD")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}: {body}");
        assert!(body["errors"]["total"].is_string(), "{body}");
    }
}

#[tokio::test]
async fn the_interface_is_told_each_currencys_places() {
    let app = app(Field::money("total").currency_in("currency")).await;
    let meta = app.get("/admin/api/meta").await.1;
    let total = &meta["resources"][0]["fields"][1];
    assert_eq!(total["kind"], "money");
    assert_eq!(total["currency_in"], "currency");
    assert_eq!(total["decimals"], json!({ "VND": 0, "USD": 2 }));
}

#[tokio::test]
async fn one_currency_can_be_filtered_and_sorted() {
    let app = app(Field::money("total")
        .currency("USD")
        .filterable()
        .sortable())
    .await;
    for (name, total) in [("A", 500), ("B", 1250), ("C", 99)] {
        let (status, row) = app.post(ORDERS, order(name, json!(total), "USD")).await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
    }
    let (status, list) = app
        .get(&format!(
            "{ORDERS}?sort=total&f.total.from=100&f.total.to=1250"
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(names(&list), ["A", "B"]);
}

#[tokio::test]
async fn money_that_cannot_work_is_refused_at_boot() {
    let ctx = context().await;
    let total = || Field::money("total");
    for (field, wrong) in [
        (total(), "one of the two"),
        (
            total().currency("USD").currency_in("currency"),
            "one of the two",
        ),
        (total().currency("usd"), "isn't a currency code"),
        (total().currency_in("name"), "`select`"),
        (total().currency_in("currency").filterable(), "`filterable`"),
        (Field::money("name").currency("USD"), "integer column"),
        (Field::number("total").currency("USD"), "only `money`"),
    ] {
        let error = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(orders_resource(field))
            .mount(Router::new(), &ctx)
            .expect_err("mounted");
        assert!(error.to_string().contains(wrong), "{error}");
    }
    let bulk = orders_resource(total().currency_in("currency")).bulk_editable(&["total"]);
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(bulk)
        .mount(Router::new(), &ctx)
        .expect_err("mounted");
    assert!(error.to_string().contains("in bulk"), "{error}");
}

fn refund(fields: [Field; 2]) -> Resource {
    let action = CustomAction::new("refund", "Refund", |_, _| async { Ok(String::new()) });
    let action = fields.into_iter().fold(action, CustomAction::field);
    orders_resource(Field::money("total").currency("USD")).action(action)
}

#[tokio::test]
async fn an_actions_amount_is_set_up_like_a_records() {
    let ctx = context().await;
    let table = Schema::new(DbBackend::Sqlite).create_table_from_entity(orders::Entity);
    ctx.db.execute(&table).await.unwrap();
    let active_admin = |resource| {
        ActiveAdmin::new("Test")
            .open_by_default()
            .resource(resource)
            .authorize(|_, _| async { true })
    };
    let amount = || Field::money("amount").currency_in("currency");
    let router = active_admin(refund([amount(), currencies()]))
        .mount(Router::new(), &ctx)
        .unwrap();
    let meta = App { router }.get("/admin/api/meta").await.1;
    let amount_told = &meta["resources"][0]["actions"][0]["fields"][0];
    assert_eq!(
        amount_told["decimals"],
        json!({ "VND": 0, "USD": 2 }),
        "{meta}"
    );

    let error = active_admin(refund([amount(), Field::text("currency")]))
        .mount(Router::new(), &ctx)
        .expect_err("mounted");
    assert!(error.to_string().contains("`select`"), "{error}");
}
