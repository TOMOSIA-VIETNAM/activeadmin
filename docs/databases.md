# Databases

| Database | Tested in CI with |
|---|---|
| SQLite | the version in `sqlx` |
| PostgreSQL | 17 |
| MySQL | 8.0 |
| MariaDB | 11 |

The panel uses the app's own SeaORM connection, so there is nothing to set up.
Loco's own features cover PostgreSQL and SQLite. An app on MySQL or MariaDB
turns the driver on itself:

```toml
sea-orm = { version = "2.0", features = ["sqlx-mysql"] }
```

`cargo activeadmin install` and the migrations it generates work the same on all
four.

## Differences

- **Search and case.** SQLite ignores case for unaccented letters only: `đèn`
  doesn't find `Đèn`. PostgreSQL ignores it for all letters. MySQL and MariaDB
  follow the column's collation.
- **Blanks in order.** PostgreSQL puts them last going up, the others first.

## Other databases

SeaORM connects to no others, so SQL Server and Oracle can't be used directly.
A table there can still be a resource: implement `CustomRepo` with the driver
you use, as in [custom sources](resources.md). `SourceQuery` says what the list
asks for, so it can be written in that database's SQL. For SQL Server:

```rust,ignore
use activeadmin::{SourcePredicate, SourceQuery};
use serde_json::Value;

/// The page as T-SQL, with the values of `@P1`, `@P2` and so on.
fn page_sql(query: &SourceQuery) -> (String, Vec<Value>) {
    let mut values = Vec::new();
    let mut bind = |value: Value| {
        values.push(value);
        format!("@P{}", values.len())
    };
    let mut all = vec!["1 = 1".to_string()];
    if let Some((text, columns)) = &query.search {
        let text = bind(format!("%{text}%").into());
        let any: Vec<_> = columns.iter().map(|c| format!("[{c}] LIKE {text}")).collect();
        all.push(format!("({})", any.join(" OR ")));
    }
    for (column, predicate) in &query.filters {
        all.push(match predicate {
            SourcePredicate::Equals(value) => format!("[{column}] = {}", bind(value.clone())),
            SourcePredicate::In(list) if list.is_empty() => "1 = 0".into(),
            SourcePredicate::In(list) => {
                let list: Vec<_> = list.iter().map(|value| bind(value.clone())).collect();
                format!("[{column}] IN ({})", list.join(", "))
            }
            SourcePredicate::Contains(text) => {
                format!("[{column}] LIKE {}", bind(format!("%{text}%").into()))
            }
            SourcePredicate::From(value) => format!("[{column}] >= {}", bind(value.clone())),
            SourcePredicate::To(value) => format!("[{column}] <= {}", bind(value.clone())),
            SourcePredicate::Present(true) => format!("[{column}] IS NOT NULL"),
            SourcePredicate::Present(false) => format!("[{column}] IS NULL"),
            // One added later: show nothing rather than leave a filter out.
            _ => "1 = 0".into(),
        });
    }
    let order: Vec<_> = query.sort.iter()
        .map(|(column, down)| format!("[{column}] {}", if *down { "DESC" } else { "ASC" }))
        .collect();
    let sql = format!(
        "SELECT id, name FROM customers WHERE {} ORDER BY {} \
         OFFSET {} ROWS FETCH NEXT {} ROWS ONLY",
        all.join(" AND "), order.join(", "), query.offset, query.limit,
    );
    (sql, values)
}
```

`page` also returns how many rows match: run the same `WHERE` with `COUNT(*)`.
When `limit` is zero only that count is asked for, and SQL Server refuses to
fetch zero rows, so skip the page then. `SourceQuery` names only the columns
your source declares.

Databases that speak the PostgreSQL or MySQL protocol, such as CockroachDB and
TiDB, may work, but aren't tested.

## Run the tests on a server

`tests/databases.rs` runs on SQLite unless it's given a server whose user may
create databases. Each test makes its own database and drops it.

```bash
ACTIVEADMIN_TEST_DATABASE=postgres://postgres:test@localhost/postgres \
  cargo test --test databases
```
