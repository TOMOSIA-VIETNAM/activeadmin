use activeadmin::Mount;
use activeadmin::{
    ActiveAdmin, Context, Notification, NotificationLevel, Notifications, Rows, Tenant,
};
use axum::{http::StatusCode, Router};
use chrono::{Duration, Utc};
use sea_orm::{ColumnTrait, Condition, ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};

use crate::support::{context, item, products, products_resource, App, PRODUCTS};

macro_rules! notification_model {
    ($module:ident, $table:literal, $id:ty, $increment:literal) => {
        pub(super) mod $module {
            use sea_orm::entity::prelude::*;
            use serde::{Deserialize, Serialize};

            #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
            #[sea_orm(table_name = $table)]
            pub struct Model {
                #[sea_orm(primary_key, auto_increment = $increment)]
                pub id: $id,
                pub recipient_pid: String,
                pub title: String,
                pub body: Option<String>,
                pub level: String,
                pub resource: Option<String>,
                pub record_id: Option<String>,
                pub created_at: DateTimeWithTimeZone,
                pub expires_at: DateTimeWithTimeZone,
                pub read_at: Option<DateTimeWithTimeZone>,
            }

            #[derive(Clone, Debug, EnumIter, DeriveRelation)]
            pub enum Relation {}

            impl ActiveModelBehavior for ActiveModel {}
        }
    };
}

notification_model!(entity, "admin_notifications", i64, true);
notification_model!(uuid_entity, "uuid_notifications", uuid::Uuid, false);
notification_model!(string_entity, "string_notifications", String, false);

const INBOX: &str = "/admin/api/notifications";

pub(super) fn notifications() -> Notifications {
    Notifications::new::<entity::Entity, entity::ActiveModel>()
}

pub(super) async fn create_table(ctx: &Context) {
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(entity::Entity))
        .await
        .unwrap();
}

fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Inbox")
        .open_by_default()
        .locales(&["en", "vi"])
        .authorize(|_, pid| async move { matches!(pid.as_str(), "admin" | "staff") })
        .resource(products_resource().rows(|_, pid| async move {
            if pid == "staff" {
                Condition::all()
                    .add(products::Column::Status.eq("draft"))
                    .into()
            } else {
                Rows::All
            }
        }))
        .resource(crate::support::categories_resource())
}

async fn as_staff(app: &App, method: &str, path: &str) -> (StatusCode, Value) {
    app.send(method, path, Some("staff"), None, Some("vi"))
        .await
}

#[tokio::test]
async fn recipients_rows_read_state_and_expiration_limit_the_inbox() {
    let ctx = context().await;
    let data = activeadmin::context_of(&ctx);
    create_table(&data).await;
    let inbox = notifications();
    let app = App {
        router: active_admin()
            .notifications(inbox.clone())
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let visible = app.product("Visible", 1).await;
    let (status, private) = app.post(PRODUCTS, item("Private", "published")).await;
    assert_eq!(status, StatusCode::CREATED);
    let private = private["id"].as_i64().unwrap();
    let plain = inbox
        .send(&data, "staff", Notification::new("Inbox message"))
        .await
        .unwrap();
    let linked = inbox
        .send(
            &data,
            "staff",
            Notification::new("Stock count finished")
                .body("Review the product")
                .level(NotificationLevel::Success)
                .record("products", visible.into()),
        )
        .await
        .unwrap();
    let hidden = inbox
        .send(
            &data,
            "staff",
            Notification::new("Private product").record("products", private.into()),
        )
        .await
        .unwrap();
    let other = inbox
        .send(&data, "admin", Notification::new("Other recipient"))
        .await
        .unwrap();
    let expired = inbox
        .send(
            &data,
            "staff",
            Notification::new("Expired").expires_at(Utc::now() - Duration::days(1)),
        )
        .await
        .unwrap();

    let (status, body) = as_staff(&app, "GET", INBOX).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = body["notifications"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["id"], linked.to_string());
    assert_eq!(rows[0]["level"], "success");
    assert_eq!(
        rows[0]["record"],
        json!({"resource":"products","id":visible.to_string()})
    );
    assert_eq!(rows[0]["read"], false);
    assert_eq!(rows[1]["id"], plain.to_string());

    let unread = format!("{INBOX}/unread");
    assert_eq!(as_staff(&app, "GET", &unread).await.1["unread"], 2);
    assert_eq!(
        app.send("GET", INBOX, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    for id in [hidden, other, expired] {
        assert_eq!(
            as_staff(&app, "PATCH", &format!("{INBOX}/{id}/read"))
                .await
                .0,
            StatusCode::NOT_FOUND
        );
    }
    for _ in 0..2 {
        assert_eq!(
            as_staff(&app, "PATCH", &format!("{INBOX}/{plain}/read"))
                .await
                .0,
            StatusCode::NO_CONTENT
        );
    }
    assert_eq!(as_staff(&app, "GET", &unread).await.1["unread"], 1);
    assert_eq!(
        as_staff(&app, "GET", INBOX).await.1["notifications"][1]["read"],
        true
    );

    let (status, updated) = app
        .patch(
            &format!("{PRODUCTS}/{visible}"),
            json!({"status":"published"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(as_staff(&app, "GET", &unread).await.1["unread"], 0);
    assert_eq!(
        as_staff(&app, "PATCH", &format!("{INBOX}/{linked}/read"))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(inbox.purge_expired(&data).await.unwrap(), 1);
    assert_eq!(inbox.purge_expired(&data).await.unwrap(), 0);
}

#[tokio::test]
async fn tenant_inboxes_keep_same_pid_notices_separate_and_page_results() {
    let identity = context().await;
    let north = activeadmin::context_of(&context().await);
    let south = activeadmin::context_of(&context().await);
    create_table(&north).await;
    create_table(&south).await;
    let inbox = notifications();
    for number in 0..22 {
        inbox
            .send(
                &north,
                "staff",
                Notification::new(format!("North {number}")),
            )
            .await
            .unwrap();
    }
    inbox
        .send(&south, "staff", Notification::new("South only"))
        .await
        .unwrap();
    let app = App {
        router: active_admin()
            .tenants(
                [
                    Tenant::new("north", "North", north),
                    Tenant::new("south", "South", south),
                ],
                |_, pid| async move {
                    if pid == "staff" {
                        vec!["north".into()]
                    } else {
                        vec![]
                    }
                },
            )
            .notifications(inbox)
            .mount(Router::new(), &identity)
            .unwrap(),
    };
    let north = "/admin/api/tenants/north/notifications";
    let (status, first) = as_staff(&app, "GET", north).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["notifications"].as_array().unwrap().len(), 20);
    assert_eq!(first["notifications"][0]["title"], "North 21");
    assert_eq!(first["more"], true);
    let (_, second) = as_staff(&app, "GET", &format!("{north}?page=2")).await;
    assert_eq!(second["notifications"].as_array().unwrap().len(), 2);
    assert_eq!(second["notifications"][0]["title"], "North 1");
    assert_eq!(second["more"], false);
    assert_eq!(
        as_staff(&app, "GET", "/admin/api/tenants/south/notifications")
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        as_staff(&app, "GET", &format!("{north}?page=0")).await,
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"message":"Hãy dùng số nguyên dương cho trang thông báo."})
        )
    );
}

#[tokio::test]
async fn validates_the_opt_in_model_at_mount() {
    let ctx = context().await;
    let model = Notifications::new::<products::Entity, products::ActiveModel>();
    let error = active_admin()
        .notifications(model)
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(error.to_string().contains("recipient_pid"), "{error}");
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let (status, meta) = app.get("/admin/api/meta").await;
    assert_eq!(status, StatusCode::OK);
    assert!(meta.get("notifications").is_none());
    assert_eq!(as_staff(&app, "GET", INBOX).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn validates_primary_key_type_and_delivers_to_a_uuid_table() {
    let ctx = context().await;
    let data = activeadmin::context_of(&ctx);
    let invalid = Notifications::new::<string_entity::Entity, string_entity::ActiveModel>();
    assert!(invalid
        .send(&data, "staff", Notification::new("Invalid"))
        .await
        .is_err());
    let problem = active_admin()
        .notifications(invalid)
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(problem.to_string().contains("primary key"), "{problem}");

    data.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(uuid_entity::Entity))
        .await
        .unwrap();
    let inbox = Notifications::new::<uuid_entity::Entity, uuid_entity::ActiveModel>();
    let id = inbox
        .send(&data, "staff", Notification::new("UUID notice"))
        .await
        .unwrap();
    assert!(matches!(id, activeadmin::Id::Uuid(_)));
    let app = App {
        router: active_admin()
            .notifications(inbox)
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (status, body) = as_staff(&app, "GET", INBOX).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["notifications"][0]["id"], id.to_string());
    assert_eq!(
        as_staff(&app, "PATCH", &format!("{INBOX}/{id}/read"))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
}
