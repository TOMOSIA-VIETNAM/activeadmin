use activeadmin::Mount;
use std::{collections::BTreeMap, sync::Mutex};

use activeadmin::{
    Action, ActiveAdmin, CustomRepo, Field, Id, Resource, Rows, SourceColumn, SourcePage,
    SourcePredicate, SourceQuery,
};
use axum::{http::StatusCode, routing::get, Json, Router};
use sea_orm::{ColumnType, ConnectionTrait, Statement};
use serde_json::{json, Map, Value};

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
        router: ActiveAdmin::new("Test")
            .open_by_default()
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
        router: ActiveAdmin::new("Test")
            .open_by_default()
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
        let err = ActiveAdmin::new("Test")
            .open_by_default()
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
        router: ActiveAdmin::new("Test")
            .open_by_default()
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

/// A table read with SQL of the app's own, as one in a database that SeaORM
/// doesn't connect to is. `docs/databases.md` has the same for SQL Server.
struct SqlCustomers(sea_orm::DatabaseConnection);

/// The `WHERE` that `query` asks for, and the values of its `?`s.
fn conditions(query: &SourceQuery) -> (String, Vec<sea_orm::Value>) {
    let mut all = vec!["1 = 1".to_string()];
    let mut values: Vec<sea_orm::Value> = Vec::new();
    let mut bind = |value: &Value| {
        values.push(match value {
            Value::Number(number) => number.as_i64().into(),
            Value::String(text) => text.clone().into(),
            other => other.to_string().into(),
        });
        "?"
    };
    let within = |text: &str| Value::String(format!("%{text}%"));
    if let Some((text, columns)) = &query.search {
        let any: Vec<_> = columns
            .iter()
            .map(|column| format!("{column} LIKE {}", bind(&within(text))))
            .collect();
        all.push(format!("({})", any.join(" OR ")));
    }
    for (column, predicate) in &query.filters {
        all.push(match predicate {
            SourcePredicate::Equals(value) => format!("{column} = {}", bind(value)),
            SourcePredicate::In(values) if values.is_empty() => "1 = 0".into(),
            SourcePredicate::In(values) => {
                let list: Vec<_> = values.iter().map(&mut bind).collect();
                format!("{column} IN ({})", list.join(", "))
            }
            SourcePredicate::Contains(text) => {
                format!("{column} LIKE {}", bind(&within(text)))
            }
            SourcePredicate::From(value) => format!("{column} >= {}", bind(value)),
            SourcePredicate::To(value) => format!("{column} <= {}", bind(value)),
            SourcePredicate::Present(true) => format!("{column} IS NOT NULL"),
            SourcePredicate::Present(false) => format!("{column} IS NULL"),
            _ => "1 = 0".into(),
        });
    }
    (all.join(" AND "), values)
}

impl SqlCustomers {
    async fn read(&self, sql: String, values: Vec<sea_orm::Value>) -> Result<Vec<Value>, String> {
        let statement = Statement::from_sql_and_values(self.0.get_database_backend(), sql, values);
        let rows = self.0.query_all_raw(statement).await;
        rows.map_err(|error| error.to_string())?
            .iter()
            .map(|row| {
                Ok(json!({
                    "id": row.try_get::<i64>("", "id")?,
                    "name": row.try_get::<String>("", "name")?,
                    "status": row.try_get::<String>("", "status")?,
                }))
            })
            .collect::<Result<_, sea_orm::DbErr>>()
            .map_err(|error| error.to_string())
    }
}

impl CustomRepo for SqlCustomers {
    fn columns(&self) -> Vec<SourceColumn> {
        columns()
    }

    async fn page(&self, query: SourceQuery) -> Result<SourcePage, String> {
        let (filter, values) = conditions(&query);
        // The columns are the declared ones: the panel refuses any other.
        let order: Vec<_> = query
            .sort
            .iter()
            .map(|(column, down)| format!("{column} {}", if *down { "DESC" } else { "ASC" }))
            .collect();
        let sql = format!(
            "SELECT id, name, status FROM customers WHERE {filter} ORDER BY {} LIMIT {} OFFSET {}",
            order.join(", "),
            query.limit,
            query.offset,
        );
        let records = self.read(sql, values.clone()).await?;
        let count = format!("SELECT COUNT(*) AS total FROM customers WHERE {filter}");
        let count = Statement::from_sql_and_values(self.0.get_database_backend(), count, values);
        let total = self.0.query_one_raw(count).await;
        let total: i64 = total
            .and_then(|row| row.expect("a count").try_get("", "total"))
            .map_err(|error| error.to_string())?;
        Ok(SourcePage {
            records,
            total: total as u64,
        })
    }

    async fn find(&self, id: Id) -> Result<Option<Value>, String> {
        let sql = "SELECT id, name, status FROM customers WHERE id = ?";
        let found = self.read(sql.into(), vec![id.as_i64().into()]).await?;
        Ok(found.into_iter().next())
    }
}

#[tokio::test]
async fn a_table_read_with_the_apps_own_sql_is_searched_filtered_sorted_and_paged() {
    let ctx = context().await;
    ctx.db
        .execute_unprepared(
            "CREATE TABLE customers (id INTEGER PRIMARY KEY, name TEXT, status TEXT);
             INSERT INTO customers VALUES (4, 'Ada', 'active'), (8, 'Alan', 'inactive'),
                 (16, 'Grace', 'active')",
        )
        .await
        .unwrap();
    let source = SqlCustomers(ctx.db.clone());
    let app = App {
        router: ActiveAdmin::new("Test")
            .open_by_default()
            .resource(fields(Resource::custom("customers", "Customers", source)))
            .authorize(|_, _| async { true })
            .mount(Router::new(), &ctx)
            .unwrap(),
    };
    for (query, names, total) in [
        ("sort=-name", vec!["Grace", "Alan"], 3),
        ("sort=-name&page=2", vec!["Ada"], 3),
        ("q=al", vec!["Alan"], 1),
        ("f.status=active&sort=name", vec!["Ada", "Grace"], 2),
    ] {
        let (status, list) = app.get(&format!("{RECORDS}?{query}")).await;
        assert_eq!(status, StatusCode::OK, "{list}");
        let found: Vec<_> = list["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            (found, list["total"].as_i64()),
            (names, Some(total)),
            "{query}"
        );
    }
    let (status, row) = app.get(&format!("{RECORDS}/8")).await;
    assert_eq!((status, &row["name"]), (StatusCode::OK, &json!("Alan")));
    assert_eq!(
        app.get(&format!("{RECORDS}/9")).await.0,
        StatusCode::NOT_FOUND
    );
}
