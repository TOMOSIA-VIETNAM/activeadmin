use activeadmin::Mount;
use activeadmin::{ActiveAdmin, CustomAction, Field, Resource};
use axum::{http::StatusCode, Router};

use crate::support::{self, products};

fn products() -> Resource {
    Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
}

#[tokio::test]
async fn field_metadata_carries_hints_and_only_safe_help_markup() {
    let app = support::app_with(products()
        .field(Field::text("name")
            .tooltip("About the product")
            .label_help("Label help")
            .help_html("<strong>Keep</strong><script>discard</script><a href='javascript:discard'>Link</a>")
            .autofocus()
            .autocomplete("section-order shipping work email"))
        .field(Field::text("status").help("<em>Literal help</em>"))
        .action(CustomAction::new("run", "Run", |_, _| async { Ok("Done".into()) })
            .field(Field::text("input").label_tooltip("Action tip").autofocus().autocomplete("off"))),
    ).await;
    let (code, meta) = app.get("/admin/api/meta").await;
    assert_eq!(code, StatusCode::OK, "{meta}");
    let products = meta["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "products")
        .unwrap();
    let name = &products["fields"][0];
    assert_eq!(name["tooltip"], "About the product");
    assert_eq!(name["label_help"], "Label help");
    assert_eq!(name["autofocus"], true);
    assert_eq!(name["autocomplete"], "section-order shipping work email");
    let html = name["help_html"].as_str().unwrap();
    assert!(html.contains("<strong>Keep</strong>"), "{html}");
    assert!(
        !html.contains("javascript:") && !html.contains("discard"),
        "{html}"
    );
    assert_eq!(products["fields"][1]["help"], "<em>Literal help</em>");
    assert!(products["fields"][1].get("help_html").is_none());
    let input = &products["actions"][0]["fields"][0];
    assert_eq!(input["tooltip"], "Action tip");
    assert_eq!(input["autofocus"], true);
    assert_eq!(input["autocomplete"], "off");
}

#[tokio::test]
async fn refuses_field_hints_that_would_not_work_at_mount() {
    let ctx = support::context().await;
    for (field, option) in [
        (Field::text("name").tooltip(" "), "`tooltip`"),
        (Field::text("name").label_help(" "), "`label_help`"),
        (
            Field::text("name").help_html("<script>nothing</script>"),
            "`help_html`",
        ),
        (
            Field::text("name").hide_on_form().autofocus(),
            "`autofocus`",
        ),
        (
            Field::text("name").hide_on_form().help_html("<b>Help</b>"),
            "`help_html`",
        ),
        (
            Field::text("name").component("custom").autofocus(),
            "`autofocus`",
        ),
        (
            Field::number("price").autocomplete("invalid-token"),
            "`autocomplete`",
        ),
        (
            Field::text("name").autocomplete("work given-name"),
            "`autocomplete`",
        ),
    ] {
        let mounted = ActiveAdmin::new("Test")
            .open_by_default()
            .resource(products().field(field))
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&mounted, Err(error) if error.to_string().contains(option)),
            "{mounted:?}"
        );
    }
}
