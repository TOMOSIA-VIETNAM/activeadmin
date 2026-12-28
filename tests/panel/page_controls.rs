use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomAction, Resource, View};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{categories_resource, context, App};

pub(super) fn catalog() -> Resource {
    categories_resource()
        .action(
            CustomAction::new("publish", "Publish", |_, _| async {
                Ok("Published".into())
            })
            .visible_on(View::Show)
            .confirm(),
        )
        .action(
            CustomAction::new("sync", "Sync", |_, _| async { Ok("Synced".into()) }).standalone(),
        )
        .show_controls(|c| {
            c.edit()
                .action("publish")
                .group("More", |c| {
                    c.link("Storefront", "/shop")
                        .visible(|_, pid| async move { pid == "admin" })
                })
                .back()
        })
        .index_controls(|c| c.action("sync").create())
        .edit_controls(|c| c.save().action("publish").cancel())
}

#[tokio::test]
async fn mounted_metadata_keeps_toolbar_order_and_viewer_visibility() {
    let panel = App {
        router: ActiveAdmin::new("Shop")
            .open_by_default()
            .locales(&["en", "vi"])
            .authorize(|_, _| async { true })
            .resource(catalog())
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (status, meta) = panel.get("/admin/api/meta").await;
    assert_eq!(status, StatusCode::OK);
    let resource = &meta["resources"][0];
    assert_eq!(
        resource["show_controls"],
        json!([
            {"kind":"builtin","key":"edit"},
            {"kind":"action","key":"publish"},
            {"kind":"group","label":"More","items":[{"kind":"link","label":"Storefront","href":"/shop"}]},
            {"kind":"builtin","key":"back"},
        ])
    );
    assert_eq!(
        resource["index_controls"],
        json!([
            {"kind":"action","key":"sync"},{"kind":"builtin","key":"create"}
        ])
    );
    assert_eq!(
        resource["edit_controls"],
        json!([
            {"kind":"builtin","key":"save"},{"kind":"action","key":"publish"},{"kind":"builtin","key":"cancel"}
        ])
    );
    let (_, staff) = panel.staff("GET", "/admin/api/meta", None).await;
    assert_eq!(
        staff["resources"][0]["show_controls"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    for (lang, label) in [("en", "Page controls"), ("vi", "Điều khiển trang")] {
        let (_, locale) = panel
            .send("GET", "/admin/api/locale", None, None, Some(lang))
            .await;
        assert_eq!(locale["messages"]["actions.page_controls"], label);
    }
}

#[tokio::test]
async fn invalid_toolbar_declarations_fail_at_mount() {
    let ctx = context().await;
    for (resource, error) in [
        (
            categories_resource().show_controls(|c| c.back().back()),
            "listed twice",
        ),
        (
            categories_resource().show_controls(|c| c.save()),
            "unavailable here",
        ),
        (
            categories_resource().index_controls(|c| c.action("missing")),
            "action `missing`",
        ),
        (
            catalog().index_controls(|c| c.action("publish")),
            "action `publish`",
        ),
        (
            categories_resource().index_controls(|c| c.link("Site", "javascript:alert(1)")),
            "HTTP(S)",
        ),
        (
            categories_resource().show_controls(|c| c.visible(|_, _| async { true })),
            "follow a control",
        ),
        (
            categories_resource().show_controls(|c| {
                c.group("More", |c| c.group("Nested", |c| c.link("Site", "/shop")))
            }),
            "without nested groups",
        ),
    ] {
        let result = ActiveAdmin::new("Shop")
            .open_by_default()
            .resource(resource)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(e) if e.to_string().contains(error)),
            "{result:?}"
        );
    }
}
