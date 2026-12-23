//! The names that changed with `ActiveAdmin` go on working until 0.2.0.
#![allow(deprecated)]

use super::support::{categories, context, page, App};
use activeadmin::{CardDensity, Density, Field, Plugin, Resource, Station};
use axum::Router;

struct Labels;

impl Plugin for Labels {
    fn name(&self) -> &str {
        "labels"
    }

    fn register(&self, station: Station) -> Station {
        station.script("station.field('label', {})")
    }
}

fn station() -> Station {
    Station::new("Test")
        .density(CardDensity::Tight)
        .resource(
            Resource::new::<categories::Entity, categories::ActiveModel>("categories", "C")
                .field(Field::text("name").component("label")),
        )
        .plugin(Labels)
        .authorize(|_, _| async { true })
}

#[tokio::test]
async fn an_app_written_with_the_old_names_still_runs() {
    let router = station().mount(Router::new(), &context().await).unwrap();
    let app = App { router };
    let meta = app.get("/admin/api/meta").await.1;
    assert_eq!(meta["resources"][0]["fields"][0]["component"], "label");
    let script = page(&app, "/admin/custom.js").await.1;
    let object = script.find("window.station = window.activeadmin;").unwrap();
    assert!(object < script.find("station.field('label'").unwrap());

    let _: Density = CardDensity::Relaxed;
}
