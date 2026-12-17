use std::{collections::BTreeMap, sync::Mutex};

use axum::{http::StatusCode, routing::get, Json, Router};
use sea_orm::ColumnType;
use serde_json::{json, Map, Value};
use stationmaster::{
    Action, CustomRepo, Field, Id, Resource, Rows, SourceColumn, SourcePage, SourceQuery, Station,
};

use crate::support::{context, App};

const RECORDS: &str = "/admin/api/resources/customers";

fn columns() -> Vec<SourceColumn> {
    [
        ("id", ColumnType::BigInteger),
        ("name", ColumnType::Text),
        ("status", ColumnType::Text),
    ]
    .into_iter()
    .map(|(name, kind)| SourceColumn {
        name: name.into(),
        kind,
        nullable: false,
    })
    .collect()
}

fn fields(resource: Resource) -> Resource {
    resource
        .field(Field::text("name").searchable().sortable())
        .field(
            Field::select("status", &[("active", "Active"), ("inactive", "Inactive")]).filterable(),
        )
        .per_page(2)
}

fn sample() -> Vec<Value> {
    vec![
        json!({ "id": 4, "name": "Ada", "status": "active", "secret": "unlisted value" }),
        json!({ "id": 8, "name": "Alan", "status": "inactive" }),
        json!({ "id": 16, "name": "Grace", "status": "active" }),
    ]
}

struct HttpCustomers {
    client: reqwest::Client,
    url: String,
}

impl HttpCustomers {
    async fn read(&self) -> Result<Vec<Value>, String> {
        self.client
            .get(&self.url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| error.to_string())?
            .json::<Vec<Value>>()
            .await
            .map_err(|error| error.to_string())
    }
}

impl CustomRepo for HttpCustomers {
    fn columns(&self) -> Vec<SourceColumn> {
        columns()
    }

    async fn page(&self, query: SourceQuery) -> Result<SourcePage, String> {
        Ok(query.select(&self.read().await?))
    }

    async fn find(&self, id: Id) -> Result<Option<Value>, String> {
        Ok(self
            .read()
            .await?
            .into_iter()
            .find(|row| row["id"].as_i64() == id.as_i64()))
    }
}

#[tokio::test]
async fn a_real_http_source_uses_normal_read_routes_filtering_and_permissions() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/customers", listener.local_addr().unwrap());
    let serve = tokio::spawn(async move {
        let upstream = Router::new().route("/customers", get(|| async { Json(sample()) }));
        axum::serve(listener, upstream).await.unwrap();
    });
    let resource = fields(Resource::custom(
        "customers",
        "Customers",
        HttpCustomers {
            client: reqwest::Client::new(),
            url,
        },
    ))
    .authorize(|_, pid, _| async move { pid != "visitor" });
    let ctx = context().await;
    let app = App {
        router: Station::new("Test")
            .locales(&["en", "vi"])
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (status, sorted) = app.get(&format!("{RECORDS}?sort=name&page=2")).await;
    assert_eq!(status, StatusCode::OK, "{sorted}");
    assert_eq!(sorted["total"], 3);
    assert_eq!(sorted["rows"][0]["name"], "Grace");
    let (_, found) = app
        .get(&format!("{RECORDS}?q=a&f.status=active&sort=name"))
        .await;
    assert_eq!(found["total"], 2);
    assert_eq!(found["rows"][0]["name"], "Ada");
    let (status, row) = app.get(&format!("{RECORDS}/4")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(row["name"], "Ada");
    assert!(row.get("secret").is_none());
    assert_eq!(
        app.get(&format!("{RECORDS}/9")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.as_user("visitor", "GET", RECORDS, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.post(RECORDS, json!({"name":"Unwanted","status":"active"}))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    serve.abort();
    let _ = serve.await;
    for (lang, message) in [
        ("en", "The record source could not complete this request."),
        (
            "vi",
            "Nguồn dữ liệu bản ghi không thể thực hiện yêu cầu này.",
        ),
    ] {
        let (status, body) = app
            .send("GET", RECORDS, Some("admin"), None, Some(lang))
            .await;
        assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
        assert_eq!(body["message"], message);
    }
}

#[tokio::test]
async fn arrays_work_without_an_entity_and_invalid_declarations_fail_at_mount() {
    let ctx = context().await;
    let array = || Resource::array("customers", "Customers", columns(), sample());
    let app = App {
        router: Station::new("Test")
            .resource(fields(array()))
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    let (status, page) = app.get(RECORDS).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["rows"][0]["id"], 16);
    for (resource, expected) in [
        (array().field(Field::text("missing")), "no column"),
        (array().rows(|_, _| async { Rows::All }), "SQL row rules"),
        (
            Resource::array(
                "customers",
                "Customers",
                columns(),
                vec![json!({"id":1}), json!({"id":1})],
            ),
            "distinct",
        ),
        (
            Resource::array("customers", "Customers", Vec::new(), Vec::new()),
            "non-null",
        ),
    ] {
        let err = Station::new("Test")
            .resource(resource)
            .mount(Router::new(), &ctx)
            .unwrap_err();
        assert!(err.to_string().contains(expected), "{err}");
    }
}

#[derive(Default)]
struct WritableCustomers(Mutex<BTreeMap<i64, Value>>);

impl CustomRepo for WritableCustomers {
    fn columns(&self) -> Vec<SourceColumn> {
        columns()
    }

    async fn page(&self, query: SourceQuery) -> Result<SourcePage, String> {
        let rows = self.0.lock().unwrap().values().cloned().collect::<Vec<_>>();
        Ok(query.select(&rows))
    }

    async fn find(&self, id: Id) -> Result<Option<Value>, String> {
        Ok(self.0.lock().unwrap().get(&id.as_i64().unwrap()).cloned())
    }

    fn supports(&self, _: Action) -> bool {
        true
    }

    async fn create(&self, mut values: Map<String, Value>) -> Result<Value, String> {
        let mut rows = self.0.lock().unwrap();
        let id = rows.last_key_value().map_or(1, |(id, _)| id + 1);
        values.insert("id".into(), id.into());
        let row = Value::Object(values);
        rows.insert(id, row.clone());
        Ok(row)
    }

    async fn update(&self, id: Id, patch: Map<String, Value>) -> Result<Option<Value>, String> {
        let mut rows = self.0.lock().unwrap();
        let Some(row) = rows.get_mut(&id.as_i64().unwrap()) else {
            return Ok(None);
        };
        row.as_object_mut().unwrap().extend(patch);
        Ok(Some(row.clone()))
    }

    async fn delete(&self, id: Id) -> Result<bool, String> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .remove(&id.as_i64().unwrap())
            .is_some())
    }
}

#[tokio::test]
async fn opted_in_writes_use_the_normal_validation_and_record_permissions() {
    let mut ctx = context().await;
    ctx.db = sea_orm::DatabaseConnection::default();
    let resource = fields(Resource::custom(
        "customers",
        "Customers",
        WritableCustomers::default(),
    ))
    .authorize_record(|_, pid, action, _| async move {
        action != Action::Delete || pid == "admin"
    });
    let app = App {
        router: Station::new("Test")
            .resource(resource)
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    assert_eq!(
        app.post(RECORDS, json!({"name":"Missing status"})).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (status, row) = app
        .post(RECORDS, json!({"name":"Ada","status":"active"}))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{row}");
    let path = format!("{RECORDS}/{}", row["id"]);
    let (status, updated) = app.patch(&path, json!({"status":"inactive"})).await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["status"], "inactive");
    assert_eq!(
        app.as_user("staff", "DELETE", &path, None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(app.delete(&path).await.0, StatusCode::NO_CONTENT);
    assert_eq!(app.get(&path).await.0, StatusCode::NOT_FOUND);
}
