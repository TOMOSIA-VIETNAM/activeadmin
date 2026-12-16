# Getting started

## Quick start

In a Loco app created with the SaaS starter:

```sh
cargo install --git https://github.com/tungnt1203/stationmaster stationmaster-cli

cargo stationmaster install            # add the panel to the app
cargo stationmaster resource product   # manage a table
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
cargo stationmaster resource --all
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
stationmaster = { git = "https://github.com/tungnt1203/stationmaster" }
```

   The app needs Loco's `auth` and database features, and a `users` table with
   sign-in (Loco's SaaS starter has both).
2. Describe a resource (any SeaORM entity with an integer or [UUID](#uuid-ids)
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
        .authorize(is_admin) // async fn(AppContext, user_pid: String) -> bool
        .mount(router, ctx)
}
```

4. Open `/admin`. Sign-in uses the app's `POST /api/auth/login`. Without
   `authorize`, nobody is let in.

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
