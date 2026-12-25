//! A `Context` built from a Loco `AppContext` keeps the database and storage and
//! hands the `AppContext` back.

use std::path::Path;

use activeadmin::{Context, Environment, StorageError, StorageKind};
use loco_rs::app::AppContext;
use sea_orm::ConnectionTrait;

use crate::support::context;

#[tokio::test]
async fn is_built_from_a_loco_app_context() {
    let app = context().await;
    let ctx = activeadmin::context_of(&app);

    ctx.db.execute_unprepared("SELECT 1").await.unwrap();
    let host = ctx.host::<AppContext>().expect("the app context is kept");
    assert_eq!(host.environment, app.environment);
}

#[tokio::test]
async fn host_is_none_for_another_type() {
    let ctx = activeadmin::context_of(&context().await);

    assert!(ctx.host::<String>().is_none());
}

#[tokio::test]
async fn a_context_without_a_host_app_holds_the_unit_value() {
    let app = context().await;
    let ctx = Context::new(
        app.db.clone(),
        activeadmin::context_of(&app).storage,
        Environment::Test,
        (),
    );

    assert!(ctx.host::<()>().is_some());
    assert!(ctx.host::<AppContext>().is_none());
}

#[tokio::test]
async fn files_round_trip_through_the_storage_of_the_app() {
    let ctx = activeadmin::context_of(&context().await);
    let path = Path::new("host-context/a.txt");

    ctx.storage
        .upload(path, &"hello".into())
        .await
        .expect("upload");
    assert_eq!(ctx.storage.download(path).await.unwrap(), b"hello");

    let listed = ctx
        .storage
        .list(Path::new("host-context"), true)
        .await
        .unwrap();
    assert!(listed
        .iter()
        .any(|f| !f.is_dir && f.path.ends_with("a.txt")));

    ctx.storage.delete(path).await.expect("delete");
    let gone: Result<_, StorageError> = ctx.storage.download(path).await;
    assert!(gone.is_err());
}

#[tokio::test]
async fn the_environment_and_storage_kind_follow_the_app() {
    let app = context().await;
    let ctx = activeadmin::context_of(&app);

    assert_eq!(ctx.environment.to_string(), app.environment.to_string());
    assert_eq!(ctx.environment, Environment::Test);
    assert_eq!(ctx.storage.kind(), StorageKind::Unconfigured);
}
