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

## Differences

- **Search and case.** SQLite ignores case for unaccented letters only: `đèn`
  doesn't find `Đèn`. PostgreSQL ignores it for all letters. MySQL and MariaDB
  follow the column's collation.
- **Blanks in order.** PostgreSQL puts them last going up, the others first.

## Other databases

SeaORM connects to no others, so SQL Server and Oracle can't be used directly.
A table there can still be shown by reading it yourself: see
[custom sources](resources.md).

Databases that speak the PostgreSQL or MySQL protocol, such as CockroachDB and
TiDB, may work, but aren't tested.

## Run the tests on a server

`tests/databases.rs` runs on SQLite unless it's given a server whose user may
create databases. Each test makes its own database and drops it.

```bash
ACTIVEADMIN_TEST_DATABASE=postgres://postgres:test@localhost/postgres \
  cargo test --test databases
```
