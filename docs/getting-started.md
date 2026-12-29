# Getting started

Add the panel to a Loco app, manage a first table and sign in at `/admin`. The
[quick start](#quick-start) takes three commands. The rest of the page covers
setting up by hand, [plain axum](#mount-without-loco),
[your own sign-in](#use-the-apps-own-sign-in) and
[ids that aren't integers](#uuid-ids).

## Quick start

In a Loco app created with the SaaS starter:

```sh
cargo install activeadmin-cli

cargo activeadmin install            # add the panel to the app
cargo activeadmin resource product   # manage a table
ADMIN_EMAILS=you@example.com cargo loco start
```

Only a verified email counts: follow the link Loco emails on sign-up, or set
`email_verified_at` on your own row.

Open `/admin` and sign in with that email. No account yet? Register one:

```sh
curl localhost:5150/api/auth/register -H 'Content-Type: application/json' \
  -d '{"name":"You","email":"you@example.com","password":"change-me"}'
```

`resource product` reads your model in `src/models/_entities/` and writes
`src/admin/<table>.rs`, guessing each field from its column type. Edit that file
to change labels and options.

- For a `category_id` dropdown, add `category` first.
- Columns that look secret (passwords, tokens) are left out.

![A products list in the panel, with search, filters, status badges and row actions](./images/products-list.webp)

### Add every table at once

```sh
cargo activeadmin resource --all
```

This writes a resource for each model, with the relations filled in:

- A `category_id` becomes a dropdown, without adding `category` first.
- The category's page lists the tables that point to it, with `has_many`.
- A table that only joins two others (`product_tags`: `product_id`, `tag_id`)
  becomes a `many_to_many` field on both, with no resource of its own.
- The panel's own tables and `users` are left out. Run `resource users` to add
  the sign-in table.
- It prints a note for everything it left out or couldn't decide.
- Tables that point at each other get a dropdown on one side only. The other side
  stays a plain number.

Existing files are kept, and a module isn't registered twice. To replace them,
add `--force`, here or with `resource <name> --force`.

## Set it up by hand

1. Add the dependency:

   ```toml
   activeadmin = "0.3"
   ```

   Your app needs Loco's `auth` and database features, and a `users` table with
   sign-in. Loco's SaaS starter has both.

2. Describe a resource in `src/admin/products.rs`, one file for each:

   ```rust
   use activeadmin::{Field, Resource};

   use crate::models::_entities::products::{ActiveModel, Entity};

   pub fn resource() -> Resource {
       Resource::new::<Entity, ActiveModel>("products", "Products")
           .authorize(|_, _, _| async { true }) // everyone let into the panel
           .field(Field::text("name").searchable().sortable())
           .field(Field::number("price").sortable())
           .field(Field::select("status", &[("draft", "Draft")]).filterable())
           .field(Field::textarea("description"))
           .field(Field::datetime("created_at").label("Created").sortable())
   }
   ```

   Name the fields after your own columns. It works with any SeaORM entity that
   has an integer, [UUID](#uuid-ids) or [string](#string-ids) `id`, or a
   [composite key](#composite-keys). `mount` refuses any other kind.

3. Build the panel in `src/admin/mod.rs` and say who gets in:

   ```rust
   mod products;

   use activeadmin::{ActiveAdmin, Context};

   use crate::models::users;

   pub fn active_admin() -> ActiveAdmin {
       ActiveAdmin::new("My App")
           .resource(products::resource())
           .authorize(is_admin)
   }

   /// Only this user gets in. Put your own rule here.
   async fn is_admin(ctx: Context, user_pid: String) -> bool {
       users::Model::find_by_pid(&ctx.db, &user_pid)
           .await
           // Anyone can register any address: only a verified one counts.
           .is_ok_and(|user| {
               user.email_verified_at.is_some() && user.email == "you@example.com"
           })
   }
   ```

4. Add `pub mod admin;` to `src/lib.rs`, then mount the panel in
   `impl Hooks for App` in `src/app.rs`:

   ```rust
   async fn after_routes(router: axum::Router, ctx: &AppContext) -> Result<axum::Router> {
       use activeadmin::Mount; // brings `mount` into scope

       crate::admin::active_admin().mount(router, ctx)
   }
   ```

5. Open `/admin`. Sign-in uses your app's `POST /api/auth/login`.

Everything is closed until you open it. Without `authorize` on the panel, nobody
gets in. A resource without its own
[rule](permissions.md#a-rule-for-every-resource) stays closed.

## What callbacks receive

Every function you give ActiveAdmin (`authorize`, `user_name`, actions, hooks,
card loaders) gets an `activeadmin::Context`, not Loco's `AppContext`:

| Field | What it is |
|---|---|
| `ctx.db` | Your app's database connection. |
| `ctx.storage` | Your app's file storage (`upload`, `download`, `delete`, `list`). |
| `ctx.environment` | `Development`, `Production`, `Test` or `Other(name)`. |

For anything else, such as the mailer or the job queue, ask for your app's own
state. With Loco, that is the `AppContext`:

```rust
async fn welcome(ctx: Context, user_pid: String) -> bool {
    let app = ctx.host::<AppContext>().expect("a Loco app");
    // ... app.mailer, app.queue_provider ...
    true
}
```

- `ActiveAdmin::mount` still takes the `AppContext` you already have.
- `Tenant::new` takes a `Context`: pass `activeadmin::context_of(&app)`.
- A closure with inferred argument types (`|ctx, pid| async move { ... }`) needs
  no change.

### Share data within a request

Load something once, such as the user's permissions, and use it in every rule of
the same request. Use `ActiveAdmin::context` when the lookup always succeeds, or
`ActiveAdmin::try_context` when it can fail:

```rust,ignore
struct Viewer {
    can_use_panel: bool,
    can_read_products: bool,
}

let panel = ActiveAdmin::new("Shop")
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

Read the value with `ctx.shared::<Viewer>()` in permission and row rules, field
callbacks, save hooks and card loaders. An action reads it through `action.ctx`.

- The function runs once per request: after the user is identified, and before
  panel authorization, MFA and tenant membership rules.
- It gets the identity database and your app's state, even when the request
  selects a tenant. Tenant data callbacks still get their tenant's database and
  storage.
- `ctx.request()` gives the user's PID, selected tenant, locale, HTTP method and
  path.
- Clones of the context share the value. A queued action keeps the one from the
  request that queued it.
- Assets and the locale catalog, which need no sign-in, skip it.
- A failed lookup returns a localized 503.
- A panel has one such function.

## Mount without Loco

`ActiveAdmin::mount` is for Loco: it uses your app's JWT to sign users in. On
plain axum, turn off the default features, build an `activeadmin::Context`
yourself and call `mount_with`:

```toml
activeadmin = { version = "0.3", default-features = false }
```

```rust
use activeadmin::Mount; // brings `mount_with` into scope

let ctx = Context::new(db, storage, Environment::Production, ());
let router = ActiveAdmin::new("My App")
    .resource(products::resource())
    .authenticate(session_user) // async fn(Context, HeaderMap) -> Option<Identity>
    .auth_paths("/sign-in", "/sign-out")
    .authorize(is_admin)
    .signing_key(secret) // with `mfa` or cursor pagination
    .mount_with(router, ctx)?;
```

- `storage` is an `activeadmin::Storage` over your own `StorageDriver` (`upload`,
  `download`, `delete`, `list`).
- The last argument of `Context::new` is whatever state your callbacks should
  reach with `ctx.host::<T>()`. Pass `()` if there is none.
- `authenticate` and `auth_paths` are required: `mount_with` fails when nothing
  signs users in. The error is an `activeadmin::Error`.
- The `loco` feature, on by default, brings `loco-rs`, `ActiveAdmin::mount` and
  the `testing` helpers. Without it, none of them is built.

## Mount at a custom path

The panel is at `/admin` by default. To move it, set the path before `mount` in
`Hooks::after_routes`:

```rust
ActiveAdmin::new("My App")
    .path("/staff/backoffice")
    .resource(products::resource())
    .authorize(is_admin)
    .mount(router, ctx)
```

Pages, API, scripts, styles and uploaded rich-text images all move under
`/staff/backoffice`. Saved rich-text images use the new address when the panel
loads them.

- Sign-in stays at `/api/auth/login`, or at the URLs you declare.
- Use the new prefix in URLs you write yourself, such as menu links and action
  redirects.
- Pick a path your site doesn't use. Each segment can hold ASCII letters, digits
  and `-._~`. A final slash is optional. `/` is fine if the panel owns the root.
- `mount` rejects invalid paths, such as ones with a host, query, fragment or
  route parameters.
- When you run the frontend dev server separately, set the same path:
  `ACTIVEADMIN_PATH=/staff/backoffice npm run dev` in `activeadmin-ui/frontend/`.

## Mount several panels

One app can have several panels, say one for staff and one for sellers. Mount
each on the router the previous one returned:

```rust,ignore
async fn after_routes(router: axum::Router, ctx: &AppContext) -> Result<axum::Router> {
    let router = ActiveAdmin::new("Admin")
        .path("/admin")
        .resource(products::resource())
        .authorize(is_admin)
        .mount(router, ctx)?;

    ActiveAdmin::new("Seller")
        .path("/seller")
        .locale("vi")
        .resource(orders::resource())
        .authorize(is_seller)
        .mount(router, ctx)
}
```

- Each panel has its own API, scripts, styles and locale catalog.
- Give each a distinct path, and set up its authentication and row rules.
- Use full paths for links between panels.
- Browser sign-in, locale, theme and list preferences are kept per panel path. If
  you use your app's sign-in, your app decides how the session and sign-out are
  shared.

### History with several panels

Panels can share one history table. Each records and reads only its own entries,
even for the same records. For changes written outside a panel, use
`Change::new(...).panel_path("/seller")`.

Entries from older versions have no panel and belong to `/admin`. If a custom
panel you mounted before has such entries, move them by prefixing their stored
`subject_table` with the normalized path, encoded in lowercase hexadecimal,
between colons. For `/seller`, `products` becomes `:2f73656c6c6572:products`. In
a table shared by several old panels, work out each row's panel before you
migrate it.

## Use the app's own sign-in

The panel uses Loco's JWT login by default. If your app already signs people in
with cookie sessions or OAuth/OIDC, tell the panel how to identify the user and
where your sign-in and sign-out routes are:

```rust,ignore
use axum_extra::extract::cookie::CookieJar;
use activeadmin::ActiveAdmin;

let panel = ActiveAdmin::new("Shop")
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

`sessions::verify` and `users::may_use_admin` are your app's functions. The
example reads the cookie with the `axum-extra` cookie feature. `authorize` still
decides which signed-in users can open the panel.

Your routes need to do this:

- **Cookie:** issue an opaque session cookie with `Secure`, `HttpOnly` and a
  suitable `SameSite`. Use the stored user identifier as the PID.
- **Sign-in:** the panel sends the browser to your same-origin sign-in page. That
  page may redirect to SSO, and returns to `/admin` once the session exists.
- **Sign-out:** the panel sends a same-origin POST. Revoke the session, clear the
  cookie and answer with success, such as `204 No Content`.

About request checks:

- The panel sends `X-ActiveAdmin-Request: 1` on sign-out and on authenticated
  writes.
- Writes also need that header when a Loco app keeps its JWT in a cookie
  (`auth.jwt.location`). A client that sends the token in `Authorization` doesn't.
- Apply your app's CSRF checks to the sign-out endpoint.
- Allow credentialed CORS for the panel and sign-out routes only from the panel's
  origin.
- When the browser sends Fetch Metadata, the panel checks the request's site too.

### With MFA

Return
`Some(activeadmin::Identity::session(session.user_pid, session.id))`
instead of the PID alone. The second value comes from the verified session and
must change at every sign-in: the panel ties the MFA proof to it.

The proof is signed with the Loco JWT secret from the mount context, unless you
set `ActiveAdmin::signing_key`. Use a strong secret, even if your app signs users
in with cookies.

`mount` requires both auth paths with a custom authenticator, and refuses custom
auth with MFA but no signing key. With tenant routing, sign-in and the user
lookup still use the mount context.

## Caching and compression

There is nothing to set up. Browsers and CDNs keep the panel's scripts and styles
for a year, since a changed file gets a new name. The page itself, and your own
scripts, are checked on every visit and sent again only if they changed. Files
are compressed with Brotli or gzip when the browser accepts it.

## UUID ids

A UUID `id` works like any other, relations included, with nothing to configure.

Something has to create the id of a new record: a database default, or your
entity's `ActiveModelBehavior`:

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

Random ids don't say which record is newest, so lists sort by `created_at` if the
table has it.

## String ids

A string `id` (`CHAR`, `VARCHAR` or `TEXT`), such as a SKU, country code or email
address, works too. To let people type the id of a new record, declare it:

```rust
.field(Field::text("id"))
```

It is required when the column is, must be unique, can't hold control characters
and can't be changed later. A duplicate asks for a new one.

If your app creates the id (a column default, `ActiveModelBehavior` or
[`before_save`](records.md)), leave the field out. Declare it `.optional()` to
let people type one only when they want to.

Things to know:

- An id is read by its column type: `007` and `7` are two records, and a string
  that looks like a UUID stays a string. It can be up to 254 bytes, with any
  character but NUL, including `/`, `,`, spaces and non-ASCII letters.
- Columns that point at it, such as `product_id`, must be string columns at least
  as long, and so must `subject_id` in the [history](records.md). `mount` refuses
  them otherwise.
- [Obfuscated ids](permissions.md) leave string ids as they are, since you chose
  them.
- Only the exact id finds a record. If your column ignores case, `a` still isn't
  found as `A`. A key that distinguishes them needs the same comparison in the
  columns that hold it elsewhere.
- In a path, an id that looks like a page or endpoint of the panel (`new`,
  `tree`, `export` and so on), `.`, `..` or one starting with `~` gets a `~` in
  front: `/admin/products/~new`.
- In a query string with several ids, such as `?ids=`, write a `,` inside an id
  as `%2C` and a `%` as `%25`, before the usual encoding. JSON bodies take ids as
  they are.
- Records sort by `created_at` if the table has it, else by id.

## Composite keys

For a table with no `id` column and a primary key of two or more columns, name
those columns with `primary_key`:

```rust
Resource::new::<order_items::Entity, order_items::ActiveModel>("order_items", "Items")
    .primary_key(("order_id", "line_no"))
    .field(Field::belongs_to("order_id", "orders", "number"))
    .field(Field::number("line_no"))
    .field(Field::number("quantity"))
```

They must be the entity's own primary key, each an integer, UUID or string. Pass a
tuple of up to four names, or an array of any number.

### The id of a record

The panel gives each record one string id: the key values in the order you named
them, joined by `_`. Line 2 of order 7 is at `/admin/order_items/7_2`.

Inside a string value, `_` is written `~1` and `~` is written `~0`, so the key
`("a_b", 1)` is `a~1b_1`. Only that exact form finds a record: `07_2` doesn't.

In your code, `Id::parts` gives the values back and `Id::from_parts` builds an id,
for [`save_with`](records.md) or
[`search_ids`](search-and-filters.md#use-a-search-engine). A custom action can't
filter a column by the ids, so take each apart:

```rust
use sea_orm::{ColumnTrait, Condition};

let mut any = Condition::any();
for id in &ids {
    let parts = id.parts().ok_or("not a composite key")?;
    let order: i64 = parts[0].parse().map_err(|_| "not a number")?;
    let line: i32 = parts[1].parse().map_err(|_| "not a number")?;
    any = any.add(
        Condition::all()
            .add(order_items::Column::OrderId.eq(order))
            .add(order_items::Column::LineNo.eq(line)),
    );
}
```

### Creating and editing

The parts of the key are ordinary fields. They are required when their columns
are, must be unused together, and are locked once the record exists. The server
refuses a change, even one made by `before_save`.

- A [duplicate](forms.md) starts with the whole key filled in. Change one part
  before saving.
- To fill a part from your app, such as the next line number, set it in
  [`before_save`](records.md) and leave its field out.
- An id can be up to 254 bytes. A longer key is refused on create. A record
  already stored with a longer key is listed, but can't be opened, edited or
  deleted from the panel.

### What doesn't work

No single column can hold the whole id of such a record, so `mount` refuses:

- a `belongs_to`, `belongs_to_any`, `many_to_many` or `record_link` pointing at
  the resource, including one among an action's fields;
- `has_many`, `has_one`, `many_to_many`, `tree`, counts and sums declared on it.
  Its own `belongs_to` fields work, and so do a parent's `has_many`, counts and
  sums over it;
- `nested` on a parent's `has_many` whose column is part of the key;
- a part of the key used as the `reorderable` position, `lock_version`, draft
  status, an `inline_editable` or bulk-editable field, or a `mask_columns` entry;
- a field called `id`, or a table that also has an `id` column;
- a custom or array source.

A single key column not called `id` isn't supported either.

Also:

- `subject_id` in the [history](records.md) must be a string column, and so must
  the record id columns of other panel tables.
- [Obfuscated ids](permissions.md) don't apply: the id shows the key values as
  stored. If a number in a key must stay hidden, leave `obfuscate_ids` out.
- Records sort by `created_at` if the table has it, else by the key columns.
