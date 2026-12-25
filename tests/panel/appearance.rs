use activeadmin::Mount;
use activeadmin::{ActiveAdmin, Appearance, Csp};
use axum::{http::StatusCode, Router};
use serde_json::json;

use crate::support::{context, page, App};

const COLORS: [&str; 6] = [
    "#111111", "#222222", "#333333", "#444444", "#555555", "#666666",
];

pub(super) fn appearance() -> Appearance {
    Appearance::auto()
        .accent("#4f46e5")
        .neutral("#64748b")
        .chart_colors(COLORS)
        .logo("/branding/logo.svg")
        .logo_dark("/branding/dark.svg")
        .logo_mobile("/branding/mobile.svg")
        .favicon("/branding/icon.png?v=1&kind=small")
}

#[tokio::test]
async fn appearance_is_served_with_the_panel_and_combines_with_custom_styles() {
    let app = App {
        router: ActiveAdmin::new("Shop")
            .open_by_default()
            .appearance(appearance())
            .style("main { font-size: 14px; }")
            .csp(Csp::strict())
            .locales(&["en", "vi"])
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (status, html) = page(&app, "/admin/products/1").await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains(r#"data-theme-default="auto" data-theme="auto""#));
    assert!(html.contains(r#"<link rel="icon" href="/branding/icon.png?v=1&amp;kind=small">"#));
    assert!(html.find("/admin/static/theme.js").unwrap() < html.find("/admin/static/js/").unwrap());
    assert!(html.contains("/admin/custom.css"));
    assert_eq!(page(&app, "/admin/static/theme.js").await.0, StatusCode::OK);

    let (status, css) = page(&app, "/admin/custom.css").await;
    assert_eq!(status, StatusCode::OK);
    assert!(css.contains(":root{--panel-accent:#4f46e5;--panel-neutral:#64748b;"));
    assert!(css.contains("--panel-chart-6:#666666;"));
    assert!(css.starts_with("main { font-size: 14px; }"));

    for (locale, mode) in [("en", "System"), ("vi", "Theo hệ thống")] {
        let (_, data) = app
            .send("GET", "/admin/api/locale", None, None, Some(locale))
            .await;
        assert_eq!(data["messages"]["theme.auto"], mode);
        assert_eq!(
            data["appearance"],
            json!({
                "scheme": "auto", "locked": false,
                "logo": "/branding/logo.svg",
                "logo_dark": "/branding/dark.svg",
                "logo_mobile": "/branding/mobile.svg",
            })
        );
    }
}

#[tokio::test]
async fn a_locked_theme_is_available_before_the_panel_loads() {
    let app = App {
        router: ActiveAdmin::new("Shop")
            .open_by_default()
            .appearance(Appearance::dark().lock())
            .mount(Router::new(), &context().await)
            .unwrap(),
    };
    let (_, html) = page(&app, "/admin").await;
    assert!(html.contains(r#"data-theme="dark" data-theme-locked"#));
    let (_, data) = app.get("/admin/api/locale").await;
    assert_eq!(data["appearance"]["scheme"], "dark");
    assert_eq!(data["appearance"]["locked"], true);
}

#[tokio::test]
async fn invalid_theme_declarations_fail_at_mount() {
    let ctx = context().await;
    let mut bad_colors = COLORS;
    bad_colors[4] = "currentColor";
    for (appearance, field) in [
        (Appearance::auto().accent("red; display:none"), "accent"),
        (Appearance::auto().neutral("#123"), "neutral"),
        (Appearance::auto().chart_colors(bad_colors), "chart_colors"),
        (Appearance::auto().logo("//other.example/logo.png"), "logo"),
        (
            Appearance::auto().logo_dark("/\\other.example/logo.png"),
            "logo_dark",
        ),
        (
            Appearance::auto().logo_mobile("javascript:alert(1)"),
            "logo_mobile",
        ),
        (Appearance::auto().favicon("/icon\".png"), "favicon"),
    ] {
        let result = ActiveAdmin::new("Shop")
            .open_by_default()
            .appearance(appearance)
            .mount(Router::new(), &ctx);
        assert!(
            matches!(&result, Err(error) if error.to_string().contains(field)),
            "{result:?}"
        );
    }
}
