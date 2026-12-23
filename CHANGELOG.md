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
- Keys: string primary keys and composite primary keys (`primary_key`).
- Real-time: open panels are told when records change (`realtime`). See
  `docs/realtime.md`.
- Search: an outside search engine, such as Meilisearch or Elasticsearch, can
  answer the search box. Filters can depend on one another and take several
  values. See `docs/lists.md`.
- List views: a split list and record view, a day-grouped timeline, rows that
  expand to show details and related records, a tree for nested records,
  and cursor pagination for very large lists.
- Forms: forms filled in one step at a time (`step`), saving the edit form by
  itself (`autosave`), repeater items that hold files, records, money, rich text
  and lists, and a block builder field (`blocks`).
- Pictures: crop before upload, enforce an aspect ratio (`aspect_ratio`) and
  keep a focal point (`focal_point`).
- Panels: resource clusters with shared navigation (`cluster`), record pages
  scoped to a parent, tables embedded without the sidebar or header
  (`embed_route`), and independent panels kept apart by their mount path.
- Access: an admin can sign in as another user and go back (`impersonate`), and
  sequential record ids can be hidden in URLs and JSON (`obfuscate_ids`).
