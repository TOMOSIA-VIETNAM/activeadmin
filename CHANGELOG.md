# Changelog

## Unreleased

### Security

- `cargo activeadmin install` now lets in only a verified email from
  `ADMIN_EMAILS`. Apps installed earlier keep their `is_admin`: add the
  `email_verified_at` check to `src/admin/mod.rs`.
- `resource --all` leaves out the panel's comment and notification tables.
- The CLI ignores proxy settings for a plain `http` address on this machine.
- Markdown keeps no `class` (but a code block's language) and no `data-*`.
- `discover()` leaves out every column the developer tools treat as secret, such
  as `salt`, `pin` or `access_key`. Declare a field to show one.
- `Csp` refuses `data:`, `blob:`, `https:` and any-host sources for scripts and
  styles.
- Two resources on tables of one name in different schemas are refused at mount
  when they would share uploaded files or history.
- Impersonation asks `authorize` with the identity database, as sign-in does.
- A background job's file is refused once its user may no longer read the
  resource.
- Deleting a role records what it granted.

### Fixed

- A role that only grants `create` can fill in a new record.
- A role hiding a field no longer empties it from webhooks for everybody.
- After a version conflict, loading the other version also reloads rich text,
  code, list and nested editors, so saving keeps it.
- A delete still waiting to be undone is sent before signing out or
  impersonating.
- Saved views keep custom filters, the layout and the grouping.
- A failed "load more" can be tried again, showing a column with totals loads
  them, and a slow version comparison no longer replaces a newer one.
- Unique fields are checked across the rows of one nested save, and a row removed
  in it frees its value.
- `Sqids` keeps `min_length` whichever is set first, and hidden ids are read in
  association filters.
- Filtering in-memory data by tags or numbers finds them.
- `discover()` leaves out the discriminator column.
- The CLI adds `has_many` only where the child belongs to the parent, keeps
  secret-looking foreign keys, lets a generated datetime be edited, adds its
  rules to the panel's own `authorize`, keeps CRLF line endings, and sees a
  `[dependencies.activeadmin]` table.
- A background export reads the rows once, so changes made meanwhile can't
  repeat or drop one.
- The recent activity on the dashboard stops looking after ten batches.
- The REST API has no list for a singleton, and granting a resource twice adds up.

## 0.3.1

- The search button and the button that collapses the sidebar are in the header,
  which stays at the top of a wide screen as the page scrolls.

## 0.3.0

[docs/upgrading.md](docs/upgrading.md) says what to change in an app on 0.2.

- The panel is split in crates. `activeadmin-core` holds resources, fields,
  permissions and history and knows nothing of axum or Loco. `activeadmin-http`
  serves it over axum, `activeadmin-ui` carries the built interface,
  `activeadmin-loco` joins a Loco app, and `activeadmin` mounts them and
  re-exports the API, so the names you import stay the same.
- `mount`, `mount_with`, `routes` and `connect_webhooks` now come from the `Mount`
  trait: add `use activeadmin::Mount;`.
- `Context::from(&app_context)` is now `activeadmin::context_of(&app_context)`, and
  `Tenant::new` and `delete_unused_uploads` take that `Context` rather than an
  `AppContext`. Loco's `?` no longer converts a panel `Error`: use
  `activeadmin::loco_error`.
- The context structs handed to your callbacks (`ActionContext`, `RequestContext`,
  `PageRequest` and others) are no longer `#[non_exhaustive]`.

## 0.2.2

- Dependencies are updated: `chacha20poly1305` 0.11, `qrcode` 0.15, `geo` 0.34,
  `getrandom` 0.4 and `base64` 0.23.
- The crate docs open with what the crate does, and the documentation is now a
  searchable site at <https://tomosia-vietnam.github.io/activeadmin/>.

## 0.2.1

- The crates are licensed under MIT only. They were MIT or Apache-2.0. The license
  file is now `LICENSE`.
- The first breadcrumb reads "Home" ("Trang chủ" in Vietnamese). It showed the
  tooltip text "Go to the first page".
- Dependencies are updated: `reqwest` 0.13, `hmac` 0.13, `sha2` 0.11, `sha1` 0.11,
  `tower-http` 0.7 and `syn` 3. `reqwest` now uses its `rustls` feature.

## 0.2.0

[docs/upgrading.md](docs/upgrading.md) says what to change in an app on 0.1.

### Breaking

- A resource without an `authorize` rule or a `Policy` is closed. It used to be
  open to everyone let into the panel. `ActiveAdmin::open_by_default` brings that
  back. `explicit_authorization` does nothing now, and is deprecated.
- The old names from before `ActiveAdmin` are gone. See the table below.
- `Kind`, `Error`, `SourcePredicate` and `AssistantContext` may grow: a `match` on
  one needs a `_` arm. `SourceQuery` and what callbacks are given can no longer be
  written as struct literals.
- The parts of a `Field` are private. `Field::key` and `Field::kind` read the two
  that matter to code, the builder methods set the rest. `Choice` and `Target` are
  no longer exported.

### Security

- A file that another record holds can only be put in a record by someone who
  could download it there. Whoever knew its path could take it before.

### Building from parts

- `with` attaches any part to a panel, resource, field, dashboard, action or page
  form: a ready-made piece, a function that takes one and returns it, or several.
  Implement `Part` for your own. See [docs/parts.md](docs/parts.md).
- `Policy` holds the permissions of a resource in one type.
- `AdminResource` declares a resource as a type. `cargo activeadmin resource
  --struct` writes one.
- `ActiveAdmin::map_resource` changes a resource declared elsewhere.
- `ActiveAdmin::routes` adds API routes, only for users let into the panel, and
  `activeadmin.request` calls them from a script.
- `ActiveAdmin::translations` adds text in code, `ActiveAdmin::locales_path` moves
  the language files, and `ctx.t` gives a text in the user's language.
- `mount` refuses a field added twice to the list, the record page or the
  form. Declaring it once for the list and once for the form still works.

### New names

`Station` is now `ActiveAdmin`, and what was named after it follows. The old
names no longer work.

| Before | Now |
| --- | --- |
| `Station` | `ActiveAdmin` |
| `CardDensity` | `Density` |
| `window.station`, `station.page(...)` and the like in scripts | `window.activeadmin`, `activeadmin.page(...)` |
| `X-Station-Request` | `X-ActiveAdmin-Request` |
| `STATION_URL`, `STATION_API_TOKEN`, `STATION_MFA_TOKEN`, `STATION_LOCALE`, `STATION_PATH` | `ACTIVEADMIN_...` |
| MCP tools `station_...` | `activeadmin_...` |

- Errors from `mount` start with `activeadmin:`, not `admin station:`.
- New apps name their builder `active_admin()`. The generators keep to the names
  an app already uses.
- What the panel keeps in the browser moves to the new names by itself. Nobody
  is signed out, but a tab open since before the upgrade needs a reload.
- Folders of uploaded files, keys of tokens and the `loco_rs::station` log target
  stay as they are.

## 0.1.1

### Before you upgrade

- **Edit locks:** empty `admin_locks`, then add a unique index on
  `(resource, record_id)`. Without it two people can still both take a lock.
- **Webhooks:** the delivery log used to keep the path of each URL, which may be
  a secret (Slack's is). Delete old rows and change those secrets.
- **Scripts that sign in with a cookie** must send `X-Station-Request: 1` with
  every request that changes something. The panel and bearer tokens need nothing.
- **Impersonation** under way ends: its tokens have a new form.
- **`authorize`, `rows` and the like, called twice,** now all apply. The second
  used to replace the first. `Station::authorize` still replaces.
- **Hooks declared twice** all run. A second `save_with` or `destroy_with` is
  refused at `mount`.
- **`readonly` in a `repeater` or `blocks` item** is now held to, and a
  `datetime` there is read-only until `.editable()`, as elsewhere. `mount`
  refuses `readonly_on_edit` and `readonly_when` on an item's field.
- **`cargo activeadmin records` and `mcp`** refuse plain `http` except to this
  machine. `mcp` only reads unless started with `--allow-writes`.

### Security

- Roles are kept apart by tenant, and an impersonation reaches only the tenant
  it began in. The admin's right to it is checked on every request, and stopping
  it ends the token on the server process that stopped it: another process may
  accept it until its hour is over.
- Two-step sign-in can't be set up, given or turned off while impersonating, and
  tries are counted before they are checked.
- The record rule is checked before taking an edit lock and on history and
  versions. A record someone else is editing can't be deleted.
- A related record's name isn't shown, searched or used for ordering for users
  who may not see that column: they see `#id`.
- A title hidden by `visible_when` is left out of search and breadcrumbs.
- `obfuscate_ids` also covers singletons, breadcrumbs, previews, record links,
  table cards, and the choices and results of actions.
- Actions no longer receive the `x-mfa-token` header.
- Direct uploads, action steps and background jobs are limited for each user, so
  one can't use up everyone's.
- Exports are kept in a folder only the server's user can read.
- Markdown can't hold forms, styles or media from elsewhere.

### Fixed

- A record and its links are saved together or not at all, and a revert no
  longer undoes a save made meanwhile.
- A delete the database refuses says the record is still in use.
- PostgreSQL: a file taken off a record's `files` field is deleted.
- MySQL and MariaDB: searching a number, date or UUID column works.
- SQLite, MySQL and MariaDB: a UUID can be searched for.
- Whole numbers beyond 2^53 aren't rounded in the panel.
- Saving a long `repeater` or `blocks` list no longer slows down with the square
  of its length.
- An expired session keeps the open form, and asks to sign in over it. A tab says
  so when another one changed who is signed in.
- A form takes no typing while it's being saved, and autosave tries again after a
  server or network fault and once the user has signed in again. Esc asks before
  closing a new record with typing in it.
- **Clear filters** clears the date and the conditions too.
- `resource users` makes an app that compiles, generators read `r#` names, and
  `install` leaves the inner docs and attributes of `lib.rs` first.

### Changed

- New apps close a resource that has no `authorize` rule
  (`explicit_authorization`).
- Downloads are streamed. A `StorageDriver` can implement `download_stream`; one
  that doesn't works as before.
- The tests run on PostgreSQL, MySQL and MariaDB as well as SQLite. See
  `docs/databases.md`.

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
