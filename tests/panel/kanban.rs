use activeadmin::Mount;
use activeadmin::{Action, ActiveAdmin, Field, GridCard, Resource, Rows};
use axum::{http::StatusCode, Router};
use sea_orm::{ColumnTrait, Condition};
use serde_json::json;

use crate::support::{context, item, products, App, PRODUCTS};

fn resource(stage: Field) -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
        .field(Field::text("name").searchable())
        .field(Field::number("price").visible_if(|_, pid| async move { pid == "admin" }))
        .field(stage)
        .kanban("status", |row| GridCard {
            title: row["name"].as_str().unwrap_or_default().into(),
            body: row["price"].as_i64().map(|value| value.to_string()),
            ..GridCard::default()
        })
}

fn stages() -> Field {
    Field::select("status", &[("draft", "Draft"), ("published", "Published")])
}

#[tokio::test]
async fn board_metadata_cards_and_moves_share_panel_rules() {
    let ctx = context().await;
    let app = App {
        router: ActiveAdmin::new("Work")
            .open_by_default()
            .authorize(|_, _| async { true })
            .resource(
                resource(stages().visible_if(|_, pid| async move { pid != "no-board" }))
                    .authorize(
                        |_, pid, action| async move { pid != "reader" || action == Action::Read },
                    )
                    .authorize_record(|_, _, action, row| async move {
                        action != Action::Update || row["name"] != "Locked"
                    })
                    .rows(|_, pid| async move {
                        if pid == "admin" {
                            Rows::All
                        } else {
                            Condition::all()
                                .add(products::Column::Name.ne("Private"))
                                .into()
                        }
                    }),
            )
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let first = app.product("Visible", 17).await;
    let locked = app.product("Locked", 19).await;
    let private = app.product("Private", 29).await;
    let (_, meta) = app.get("/admin/api/meta").await;
    assert_eq!(
        meta["resources"][0]["kanban"],
        json!({"field":"status","movable":true})
    );
    let (_, hidden) = app
        .send("GET", "/admin/api/meta", Some("no-board"), None, None)
        .await;
    assert!(hidden["resources"][0].get("kanban").is_none());
    let (_, list) = app.send("GET", PRODUCTS, Some("staff"), None, None).await;
    let rows = list["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    let unlocked = rows.iter().find(|row| row["id"] == first).unwrap();
    assert_eq!(unlocked["_kanban"]["title"], "Visible");
    assert!(unlocked["_kanban"]["body"].is_null());
    let shown_locked = rows.iter().find(|row| row["id"] == locked).unwrap();
    assert_eq!(shown_locked["_can"]["update"], false);

    let move_to = |id, pid, value| {
        let app = &app;
        async move {
            app.send(
                "PATCH",
                &format!("{PRODUCTS}/{id}"),
                Some(pid),
                Some(json!({"status":value})),
                None,
            )
            .await
        }
    };
    assert_eq!(
        move_to(private, "staff", "published").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        move_to(locked, "staff", "published").await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        move_to(first, "reader", "published").await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        move_to(first, "staff", "unknown").await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (status, saved) = move_to(first, "staff", "published").await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["status"], "published");
    let (status, _) = app
        .post(PRODUCTS, item("Still a regular resource", "draft"))
        .await;
    assert_eq!(status, StatusCode::CREATED);
}

#[tokio::test]
async fn rejects_invalid_board_declarations_at_mount() {
    let ctx = context().await;
    let active_admin = || {
        ActiveAdmin::new("Work")
            .open_by_default()
            .locale("vi")
            .authorize(|_, _| async { true })
    };
    for declaration in [
        resource(Field::text("status")),
        resource(stages().hide_on_index()),
        resource(Field::select("status", &[("draft", "Draft")])),
    ] {
        let error = active_admin()
            .resource(declaration)
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(error.to_string().contains("ít nhất hai giá trị"), "{error}");
    }
}
