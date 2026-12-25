use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Field};
use axum::Router;

use crate::pivots::memberships;
use crate::support::{categories_resource, context, products_resource};

fn tagged(field: Field) -> ActiveAdmin {
    ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource().field(field))
        .resource(categories_resource())
        .authorize(|_, _| async { true })
}

fn members() -> Field {
    Field::many_to_many::<memberships::Entity, memberships::ActiveModel>(
        "members",
        "categories",
        "name",
        ("product_id", "category_id"),
    )
}

#[tokio::test]
async fn a_dual_list_reaches_the_panel_and_only_on_a_many_to_many() {
    let ctx = context().await;
    let router = tagged(members().dual_list())
        .mount(Router::new(), &ctx)
        .unwrap();
    let app = crate::support::App { router };
    let (_, meta) = app.get("/admin/api/meta").await;
    let fields = &meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap()["fields"];
    let shown = fields
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "members")
        .unwrap();
    assert_eq!(shown["dual_list"], true);
    assert!(fields
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["key"] == "members" || f.get("dual_list").is_none()));

    for wrong in [
        Field::text("name").dual_list(),
        members().as_association_table().dual_list(),
    ] {
        let refused = tagged(wrong).mount(Router::new(), &ctx);
        let error = refused.expect_err("mount should refuse").to_string();
        assert!(
            error.contains("`dual_list` needs a many_to_many"),
            "{error}"
        );
    }
}
