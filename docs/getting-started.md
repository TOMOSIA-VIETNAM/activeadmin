# Getting started

## Quick start

In a Loco app created with the SaaS starter:

```sh
cargo install activeadmin-cli

cargo activeadmin install            # add the panel to the app
cargo activeadmin resource product   # manage a table
ADMIN_EMAILS=you@example.com cargo loco start
```

Open `/admin` and sign in with that email. If you have no account yet:

```sh
curl localhost:5150/api/auth/register -H 'Content-Type: application/json' \
  -d '{"name":"You","email":"you@example.com","password":"change-me"}'
```

`resource` reads the model in `src/models/_entities/` and writes
`src/admin/<table>.rs`, guessing each field from its column type. Edit that file
to change labels or options. For a `category_id` dropdown, add `category`
first. Columns that look secret (passwords, tokens) are left out.

To do every table at once:

```sh
cargo activeadmin resource --all
```

It writes a resource for each model, each after the tables it points to, so a
`category_id` becomes a dropdown without doing `category` first. The tables that
point at one are listed on its page with `has_many`, and a table that only joins
two others (`product_tags`: `product_id`, `tag_id`) becomes a `many_to_many`
field on both, with no resource of its own. It leaves out the panel's own tables
and `users` (the sign-in table: `resource users` adds it), and prints a note for
everything it left out or couldn't decide. Files that exist are kept, and a
module already registered isn't registered twice; add `--force` to replace
them, here or with `resource <name> --force`. Tables that point at each other
get a dropdown on one side only, and the other stays a plain number.

## Set it up by hand

1. Add the dependency:

```toml
activeadmin = "0.1"
```

   The app needs Loco's `auth` and database features, and a `users` table with
   sign-in (Loco's SaaS starter has both).
2. Describe a resource (any SeaORM entity with an integer, [UUID](#uuid-ids) or [string](#string-ids)
   `id`; `mount` refuses any other kind):

```rust
Resource::new::<Entity, ActiveModel>("products", "Products")
    .field(Field::text("name").searchable().sortable())
    .field(Field::number("price").sortable())
    .field(Field::select("status", &[("draft", "Draft")]).filterable())
    .field(Field::textarea("description"))
    .field(Field::datetime("created_at").label("Created").sortable())
```

3. Mount it in `impl Hooks for App`:

```rust
async fn after_routes(router: axum::Router, ctx: &AppContext) -> Result<axum::Router> {
    Station::new("My App")
        .resource(products::resource())
        .authorize(is_admin) // async fn(Context, user_pid: String) -> bool
        .mount(router, ctx)
}
```

4. Open `/admin`. Sign-in uses the app's `POST /api/auth/login`. Without
   `authorize`, nobody is let in.

## What callbacks receive

Every callback you give Station (`authorize`, `user_name`, actions, hooks, card
loaders) receives a `activeadmin::Context`, not Loco's `AppContext`. It carries what
the panel itself needs:

- `ctx.db`: the app's database connection.
- `ctx.storage`: the app's file storage (`upload`, `download`, `delete`, `list`).
- `ctx.environment`: `Development`, `Production`, `Test` or `Other(name)`.

Anything else of the app, such as the mailer or the job queue, is on the host
state. With Loco, that is the `AppContext`:

```rust
async fn welcome(ctx: Context, user_pid: String) -> bool {
    let app = ctx.host::<AppContext>().expect("a Loco app");
    // ... app.mailer, app.queue_provider ...
    true
}
```

`Station::mount` and `Tenant::new` still take the `AppContext` you already
have, and a closure whose argument types are left to be inferred
(`|ctx, pid| async move { ... }`) needs no change.

### Share data within a request

Use `Station::context` for an async computation that always returns a value
or `Station::try_context` for a lookup that can fail. For example, load the
viewer's permissions once and use them in both the panel and resource rules:

```rust,ignore
struct Viewer {
    can_use_panel: bool,
    can_read_products: bool,
}

let panel = Station::new("Shop")
    .try_context(|identity, pid| async move {
        lookup_viewer(&identity.db, &pid).await.map_err(|error| error.to_string())
    })
    .authorize(|ctx, _| async move {
        ctx.shared::<Viewer>().is_some_and(|viewer| viewer.can_use_panel)
    })
    .resource(products::resource().authorize(|ctx, _, action| async move {
        action == Action::Read
            && ctx.shared::<Viewer>().is_some_and(|viewer| viewer.can_read_products)
    }));
```

The builder runs once after the caller's identity is verified, before the
panel authorization, MFA and tenant membership rules run. It gets the
identity database and host state, including when the request selects a
tenant. Tenant data callbacks still receive their tenant database and storage.

Read the typed value with `ctx.shared::<Viewer>()` from permission and row
rules, field callbacks, save hooks and card loaders. An action reads it via
`action.ctx`. Callbacks can also use `ctx.request()` for the caller's PID,
selected tenant, locale, HTTP method and path. Context clones share the same
value. A queued action carries the snapshot from the request that queued it.

Unauthenticated assets and the locale catalog skip the builder. A failed
lookup returns a localized 503 response. Configure one builder per station.

## Mount without Loco

`Station::mount` is the Loco entry point: it reads the app's JWT to sign users
in. An app on plain axum leaves Loco out of the build, builds a
`activeadmin::Context` itself and uses `mount_with`:

```toml
activeadmin = { version = "0.1", default-features = false }
```

```rust
let ctx = Context::new(db, storage, Environment::Production, ());
let router = Station::new("My App")
    .resource(products::resource())
    .authenticate(session_user) // async fn(Context, HeaderMap) -> Option<Identity>
    .auth_paths("/sign-in", "/sign-out")
    .authorize(is_admin)
    .signing_key(secret) // with `mfa` or cursor pagination
    .mount_with(router, ctx)?;
```

- `storage` is a `activeadmin::Storage` over your own `StorageDriver` (`upload`,
  `download`, `delete`, `list`).
- The last argument of `Context::new` is whatever state of your app callbacks
  should be able to reach with `ctx.host::<T>()`; `()` if there is none.
- The `loco` feature (on by default) is what brings `loco-rs`, `Station::mount`
  and the `testing` helpers; turn it off and none of them is built.
- `mount_with` fails when nothing signs users in, so `authenticate` and
  `auth_paths` are not optional here. The error is a `activeadmin::Error`.

## Mount at a custom path

Set the path before calling `mount` in `Hooks::after_routes`:

```rust
Station::new("My App")
    .path("/staff/backoffice")
    .resource(products::resource())
    .authorize(is_admin)
    .mount(router, ctx)
```

The panel pages, API, scripts, styles, and uploaded rich-text images are then
served under `/staff/backoffice`. Saved rich-text images use the new address
when loaded in the panel. The host app continues to own sign-in at
`/api/auth/login` or at the host's declared authentication URLs. Use the new
prefix in panel URLs you write yourself, such as custom menu links and action
redirects.

The default is `/admin`. Choose an unused path on the site. Each segment can
contain ASCII letters, digits, or `-._~`. A final slash is optional. A panel
that owns the root path can use `/`. The mount step rejects invalid paths such
as URLs with a host, query or fragment, or route parameters.

When running the frontend development server separately, set its matching path
with `STATION_PATH=/staff/backoffice npm run dev` in `frontend/`.

## Mount several panels

Mount each Station on the router returned by the previous mount:

```rust,ignore
async fn after_routes(router: axum::Router, ctx: &AppContext) -> Result<axum::Router> {
    let router = Station::new("Admin")
        .path("/admin")
        .resource(products::resource())
        .authorize(is_admin)
        .mount(router, ctx)?;

    Station::new("Seller")
        .path("/seller")
        .locale("vi")
        .resource(orders::resource())
        .authorize(is_seller)
        .mount(router, ctx)
}
```

Each panel serves its own API, scripts, styles and locale catalog. Give panels
distinct route prefixes, and configure authentication and row rules for each.
Use full paths in links between panels. Browser sign-in, locale, theme and
list preferences are kept by panel path. If you use the host's sign-in, the
host still decides how its session and sign-out are shared.

Panels can use the same history table. Each records and reads its own entries,
even when both expose the same underlying records. Use
`Change::new(...).panel_path("/seller")` for changes written outside that panel.
Unqualified entries from older versions belong to `/admin`. If a previously
mounted custom panel had its own unqualified entries, assign those entries to it
by prefixing their stored `subject_table` values with the normalized path
encoded in lowercase hexadecimal, surrounded by colons. For example,
`products` becomes `:2f73656c6c6572:products` for `/seller`. For a shared legacy
table, determine each row's panel before migrating it.

## Use the app's own sign-in

Station uses the Loco JWT login by default. When your app already uses
cookie sessions or an OAuth/OIDC provider, configure the panel with the app's
identity lookup and sign-in and sign-out routes.

```rust,ignore
use axum_extra::extract::cookie::CookieJar;
use activeadmin::Station;

let panel = Station::new("Shop")
    .authenticate(|app, headers| async move {
        let cookies = CookieJar::from_headers(&headers);
        let token = cookies.get("shop_session")?.value();

        // Use the app's existing session store. This lookup verifies the
        // token and returns only sessions that are current and unrevoked.
        let session = sessions::verify(&app.db, token).await.ok()??;
        Some(session.user_pid)
    })
    .auth_paths("/sign-in", "/sign-out")
    .authorize(|app, pid| async move { users::may_use_admin(&app.db, &pid).await });
```

This example uses the `axum-extra` cookie feature to read the cookie.
`sessions::verify` and `users::may_use_admin` are provided by the host app.
Issue the opaque session cookie with `Secure`, `HttpOnly` and a suitable
`SameSite` setting. Use the stored user identifier for the PID. The app's
`authorize` rule still decides which signed-in users can open the panel.

The panel sends the browser to the configured same-origin sign-in page. That
page may initiate an SSO redirect and return to `/admin` after it establishes
the app session. Sign-out sends a same-origin POST to the configured path.
Handle it by revoking the session, clearing its cookie, and returning a
successful response such as `204 No Content`. The panel sends the
`X-Station-Request: 1` header on sign-out and authenticated writes.
Apply your app's CSRF checks to its sign-out endpoint. Keep credentialed CORS
for the panel and the sign-out route restricted to the panel's origin. When
the browser sends Fetch Metadata, the panel checks the request site as well.

With Station MFA enabled, return
`Some(activeadmin::Identity::session(session.user_pid, session.id))`
instead of the PID alone. Use an identifier from the verified session that
changes at every new sign-in. The panel uses it to bind MFA proof to that
session. Its proof signing uses the Loco JWT secret from the mount context,
unless you set `Station::signing_key`. Set a strong secret either way, even
when the app uses cookies for sign-in.

Mount requires both local auth paths when a custom authenticator is declared,
and rejects custom auth with MFA when there is no signing key. With
tenant routing, sign-in and the app's identity lookup still use the mount
context.

## Caching and compression

Browsers, and a CDN in front of the app, keep the interface's scripts and styles
for a year: their names change when they do. The page itself, and your own
scripts, are asked about each time and sent again only once they've changed.
These files are sent with Brotli or gzip to a browser that takes it; there is
nothing to set up.

## UUID ids

A table with a UUID `id` works like any other, relations included. Nothing to
configure. Two things to know:

- Something has to make the id of a new record: a default in the database, or
  your entity's `ActiveModelBehavior`:

  ```rust
  impl ActiveModelBehavior for ActiveModel {
      fn new() -> Self {
          Self {
              id: Set(Uuid::new_v4()),
              ..ActiveModelTrait::default()
          }
      }
  }
  ```

- Random ids don't say which record is newest, so lists go by `created_at` if
  the table has it.

## String ids

A table whose `id` is a string (`CHAR`, `VARCHAR` or `TEXT`), such as a SKU, a
country code or an email address, works the same way. An id is read by the type
of its column, so `007` and `7` are two records, and a string that looks like a
UUID stays a string. It may be up to 254 bytes and hold any character but NUL,
including `/`, `,`, spaces and non-ASCII letters.

Declare the field to let people type the id of a new record:

```rust
.field(Field::text("id"))
```

It is required when the column is, checked to be unique, refuses control
characters, and can't be changed afterwards. A duplicate asks for a new one. If
your app makes the id instead, in a column default, `ActiveModelBehavior` or
[`before_save`](records.md), leave the field out, or declare it
`.optional()` to let people type one only when they like.

Things to know:

- A column that points at a string id, such as `product_id`, must be a string
  column too, and so must `subject_id` in the
  [history](records.md). `mount` refuses them otherwise. Make those columns at
  least as long as the key.
- [Obfuscated ids](permissions.md) leave string ids as they are: you chose them.
- A record is only found by exactly its id. If your column ignores case, `a` is
  not found as `A`. A key that tells the two apart needs the same comparison in
  the columns that hold it elsewhere.
- In a path, an id that reads like a page or an endpoint of the panel (`new`,
  `tree`, `export` and so on), `.`, `..`, or one starting with `~` is written
  with a `~` in front: `/admin/products/~new`. Ids in a query string that takes
  several, such as `?ids=`, write a `,` inside one as `%2C` and a `%` as `%25`,
  before the usual encoding. JSON bodies take ids as they are.
- Records are ordered by `created_at` if the table has it, else by id.
