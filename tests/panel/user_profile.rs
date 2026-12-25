use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field, MenuBar, MenuTarget, Profile, Resource, StaffRole};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{categories, categories_resource, context, App};

const META: &str = "/admin/api/meta";
const STATUS: &str = "/admin/api/status";

pub(super) fn active_admin() -> ActiveAdmin {
    ActiveAdmin::new("Shop")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(categories_resource())
        .authorize(|_, pid| async move { pid != "blocked" })
        .user_name(|_, pid| async move { Some(format!("Legacy {pid}")) })
        .user_profile(|_, pid| async move {
            match pid.as_str() {
                "admin" => Some(Profile::new(" Alex Admin ").avatar("/avatars/alex.png")),
                "developer" => {
                    Some(Profile::new("Dev Nguyen").avatar("https://images.example/avatar.png"))
                }
                "empty" => Some(Profile::new(" ").avatar("//images.example/avatar.png")),
                "invalid" => Some(
                    Profile::new("Missing image")
                        .avatar("https://user:secret@example.com/avatar.png"),
                ),
                _ => None,
            }
        })
        .staff_role(|_, pid| async move {
            match pid.as_str() {
                "admin" => Some(StaffRole::Admin),
                "developer" | "blocked" => Some(StaffRole::Developer),
                _ => None,
            }
        })
        .profile_menu(MenuBar::new().link("Edit profile", "/account", MenuTarget::Here))
}

#[tokio::test]
async fn profile_uses_the_signed_in_user_and_keeps_menu_links() {
    let app = App {
        router: active_admin()
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    for (pid, name, avatar, role) in [
        (
            "admin",
            "Alex Admin",
            json!("/avatars/alex.png"),
            json!("admin"),
        ),
        (
            "developer",
            "Dev Nguyen",
            json!("https://images.example/avatar.png"),
            json!("developer"),
        ),
        ("empty", "Legacy empty", json!(null), json!(null)),
        ("invalid", "Missing image", json!(null), json!(null)),
        ("staff", "Legacy staff", json!(null), json!(null)),
    ] {
        let (status, headers, body) = app.raw("GET", META, pid, Vec::new()).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["cache-control"], "private, no-store");
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["user"], name);
        assert_eq!(payload["user_avatar"], avatar);
        assert_eq!(payload["staff_role"], role);
        assert_eq!(payload["status_page"], !role.is_null());
        assert_eq!(
            payload["profile"],
            json!([{"label":"Edit profile","href":"/account","external":false}])
        );
    }
    assert_eq!(
        app.send("GET", META, None, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.as_user("blocked", "GET", META, None).await.0,
        StatusCode::FORBIDDEN
    );

    for (lang, role, database) in [
        ("en", "Developer", "Database backend"),
        ("vi", "Nhà phát triển", "Hệ quản trị cơ sở dữ liệu"),
    ] {
        let (_, locale) = app
            .send("GET", "/admin/api/locale", None, None, Some(lang))
            .await;
        assert_eq!(locale["messages"]["app.staff_developer"], role);
        assert_eq!(
            locale["messages"]["configuration.database_backend"],
            database
        );
    }
}

#[tokio::test]
async fn staff_role_gates_status_and_developer_diagnostics() {
    let ctx = context().await;
    let panel = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let (status, admin) = panel.get(STATUS).await;
    assert_eq!(status, StatusCode::OK);
    assert!(admin.get("diagnostics").is_none());
    let (status, dev) = panel.as_user("developer", "GET", STATUS, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        dev["diagnostics"],
        json!({"environment": ctx.environment.to_string(), "database": ctx.db.get_database_backend().as_str()})
    );
    assert_eq!(
        panel.staff("GET", STATUS, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        panel.as_user("blocked", "GET", STATUS, None).await.0,
        StatusCode::FORBIDDEN
    );

    let restricted = App {
        router: active_admin()
            .status_page(|_, pid| async move { pid == "admin" })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (_, meta) = restricted.as_user("developer", "GET", META, None).await;
    assert_eq!(meta["staff_role"], "developer");
    assert_eq!(meta["status_page"], false);
    assert_eq!(
        restricted.as_user("developer", "GET", STATUS, None).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(restricted.get(STATUS).await.0, StatusCode::OK);
}

#[tokio::test]
async fn invalid_profile_menu_and_staff_status_collision_fail_at_mount() {
    let ctx = context().await;
    let invalid = active_admin().profile_menu(MenuBar::new().link(
        "Edit",
        "javascript:alert(1)",
        MenuTarget::Here,
    ));
    assert!(
        matches!(invalid.mount(Router::new(), &ctx), Err(e) if e.to_string().contains("needs a path starting with /"))
    );
    let collision = active_admin().resource(
        Resource::new::<categories::Entity, categories::ActiveModel>("status", "Status")
            .field(Field::text("name")),
    );
    assert!(
        matches!(collision.mount(Router::new(), &ctx), Err(e) if e.to_string().contains("conflicts with `ActiveAdmin::staff_role`"))
    );
}
