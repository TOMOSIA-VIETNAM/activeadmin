//! Layout declarations reach the mounted interface and fail at boot when invalid.

use axum::{http::StatusCode, Router};
use serde_json::json;
use stationmaster::ContainerWidth;

use crate::support::{context, station, App};

#[tokio::test]
async fn panel_metadata_carries_default_and_configured_layouts() {
    let ctx = context().await;
    for (station, expected) in [
        (
            station(),
            json!({
                "sidebar": { "width": 224, "min_width": 160, "max_width": 480, "resizable": true },
                "container_width": "lg",
                "back_to_top": 400,
            }),
        ),
        (
            station()
                .sidebar_width(300)
                .sidebar_resizable(false)
                .container_width(ContainerWidth::Full)
                .back_to_top(None),
            json!({
                "sidebar": { "width": 300, "min_width": 160, "max_width": 480, "resizable": false },
                "container_width": "full",
                "back_to_top": null,
            }),
        ),
        (
            station()
                .sidebar_width(480)
                .container_width(ContainerWidth::Sm)
                .back_to_top(Some(650)),
            json!({
                "sidebar": { "width": 480, "min_width": 160, "max_width": 480, "resizable": true },
                "container_width": "sm",
                "back_to_top": 650,
            }),
        ),
    ] {
        let app = App {
            router: station.mount(Router::new(), &ctx).unwrap(),
        };
        let (status, meta) = app.get("/admin/api/meta").await;
        assert_eq!(status, StatusCode::OK, "{meta}");
        assert_eq!(meta["layout"], expected);
    }
}

#[tokio::test]
async fn mount_reports_invalid_layout_in_the_default_language() {
    let ctx = context().await;
    for (station, expected) in [
        (
            station().sidebar_width(159),
            "Sidebar width must be between 160 and 480 pixels",
        ),
        (
            station().sidebar_width(481).locale("vi"),
            "Độ rộng thanh bên phải từ 160 đến 480 pixel",
        ),
        (
            station().back_to_top(Some(0)),
            "The back-to-top threshold must be greater than zero",
        ),
        (
            station().back_to_top(Some(0)).locale("vi"),
            "Ngưỡng hiển thị nút lên đầu trang phải lớn hơn 0",
        ),
    ] {
        let error = station.mount(Router::new(), &ctx).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }
}
