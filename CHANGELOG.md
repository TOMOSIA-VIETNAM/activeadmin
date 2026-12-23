# Changelog

## 0.1.0

The first release. Station is an administration framework for Loco: describe
your tables in Rust and get a full admin panel, without writing any frontend. The README and `docs/` list what it does.

- **Loco** is the default: `Station::mount(router, &ctx)` signs users in with
  the app's own JWT and uses its storage.
- **Plain axum and other hosts**: build with `default-features = false` and use
  `Station::mount_with(router, Context::new(db, storage, environment, host))`
  with your own sign-in (`Station::authenticate`) and `StorageDriver`. See
  [Mount without Loco](docs/getting-started.md).
- **SeaORM** is the data layer, on purpose (Postgres, MySQL and SQLite).
- Callbacks (`authorize`, actions, filters, cards, hooks) receive a
  `activeadmin::Context` with `db`, `storage` and `environment`, not a Loco
  `AppContext`. The Loco `AppContext` converts into it.
- `cargo activeadmin` (the `activeadmin-cli` crate): `install`, `resource` and the
  other generators work inside a Loco app. `records` and `mcp` work from any
  directory.
- Webhooks: `Station::webhook` sends Standard Webhooks requests when records
  are created, changed or deleted, with retries through a Loco worker and a
  delivery log. See `docs/webhooks.md`.
- Developer tools: `Station::developer_tools` gives developers a Raw tab on
  record pages with secrets masked, the columns no field declares and a
  resource reference. See `docs/developer-tools.md`.
- Plugins: the `Plugin` trait, field and view renderers and styles. See
  `docs/plugins.md`.
