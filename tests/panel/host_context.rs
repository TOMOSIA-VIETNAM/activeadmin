//! A `Context` built from a Loco `AppContext` keeps the database and hands the
//! `AppContext` back.

use loco_rs::app::AppContext;
use sea_orm::ConnectionTrait;
use station::Context;

use crate::support::context;

#[tokio::test]
async fn is_built_from_a_loco_app_context() {
    let app = context().await;
    let ctx = Context::from(&app);

    ctx.db.execute_unprepared("SELECT 1").await.unwrap();
    let host = ctx.host::<AppContext>().expect("the app context is kept");
    assert_eq!(host.environment, app.environment);
}

#[tokio::test]
async fn host_is_none_for_another_type() {
    let ctx = Context::from(context().await);

    assert!(ctx.host::<String>().is_none());
}

#[tokio::test]
async fn a_context_without_a_host_app_holds_the_unit_value() {
    let ctx = Context::new(context().await.db, ());

    assert!(ctx.host::<()>().is_some());
    assert!(ctx.host::<AppContext>().is_none());
}
