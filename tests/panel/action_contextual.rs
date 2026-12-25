use activeadmin::Mount;
use activeadmin::{ActionResult, ActiveAdmin, AssocAction, CustomAction};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{
    categories_with_products, category, context, products_resource, App, PRODUCTS,
};

pub fn active_admin() -> ActiveAdmin {
    let run = CustomAction::with_context("report", "Report", |action| async move {
        Ok(action.parent.map_or_else(
            || "No owner".into(),
            |owner| format!("{} / {} / {}", owner.resource, owner.id, owner.key),
        ))
    })
    .requires(activeadmin::Action::Read);
    let start = CustomAction::with_result("prepare", "Prepare", |_| async {
        Ok(ActionResult::next("finish", "saved"))
    })
    .in_association("categories", "category_id")
    .then_action("finish");
    let finish = CustomAction::with_context("finish", "Finish", |action| async move {
        Ok(format!("{} / {}", action.parent.unwrap().id, action.state))
    })
    .in_association("categories", "category_id")
    .follow_up();
    ActiveAdmin::new("Test")
        .open_by_default()
        .locales(&["en", "vi"])
        .resource(
            categories_with_products().authorize_association(|_, pid, action| async move {
                pid != "restricted" || action != AssocAction::View
            }),
        )
        .resource(
            products_resource()
                .action(run)
                .action(start)
                .action(finish)
                .row_action("report"),
        )
        .authorize(|_, _| async { true })
}

#[tokio::test]
async fn related_actions_check_parent_access_and_every_selected_membership() {
    let ctx = context().await;
    let app = App {
        router: active_admin().mount(Router::new(), &ctx).unwrap(),
    };
    let owner = category(&app, "Owner").await;
    let outside = category(&app, "Outside").await;
    let mut ids = Vec::new();
    for (name, parent) in [("Member", owner), ("Other", outside)] {
        let (status, row) = app
            .post(
                PRODUCTS,
                json!({"name":name,"price":1,"status":"draft","category_id":parent}),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{row}");
        ids.push(row["id"].clone());
    }
    let report = format!("{PRODUCTS}/actions/report");
    let parent = json!({"resource":"categories","id":owner,"key":"category_id"});
    let report_one = json!({"ids":[ids[0]],"parent":parent});
    let (status, body) = app.post(&report, report_one.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["message"],
        format!("categories / {owner} / category_id")
    );
    assert_eq!(
        app.as_user("restricted", "POST", &report, Some(report_one.clone()))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.post(&report, json!({"ids":ids,"parent":parent}))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.post(&report, json!({"ids":[ids[0]]})).await.1["message"],
        "No owner"
    );

    let prepare = format!("{PRODUCTS}/actions/prepare");
    assert_eq!(
        app.post(&prepare, json!({"ids":[ids[0]]})).await.0,
        StatusCode::NOT_FOUND
    );
    let (status, reply) = app.post(&prepare, report_one).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    let (status, result) = app
        .post(
            &format!("{PRODUCTS}/actions/finish"),
            json!({
                "ids": [ids[1]], "continuation": reply["next"]["token"],
                "parent": {"resource":"categories","id":outside,"key":"category_id"}
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["message"], format!("{owner} / \"saved\""));
}

#[tokio::test]
async fn unknown_action_association_fails_at_mount() {
    let ctx = context().await;
    let action = CustomAction::new("report", "Report", |_, _| async { Ok(String::new()) })
        .in_association("categories", "missing");
    let error = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(categories_with_products())
        .resource(products_resource().action(action))
        .mount(Router::new(), &ctx)
        .unwrap_err();
    assert!(error.to_string().contains("declared has_many"), "{error}");
}
