<p align="center">
  <img src="site/images/logo.svg" alt="" width="80" height="80">
</p>

<h1 align="center">activeadmin</h1>

<h3 align="center">An admin panel for Rust apps.</h3>

<p align="center">
  Describe your tables. Get lists, forms, permissions and history at <code>/admin</code>.
</p>

<p align="center">
  <a href="https://crates.io/crates/activeadmin"><img src="https://img.shields.io/crates/v/activeadmin.svg" alt="Crates.io"></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue.svg" alt="License"></a>
</p>

<p align="center">
  <a href="docs/getting-started.md">Get started</a> ·
  <a href="#try-it-in-a-minute">Try the demo</a> ·
  <a href="docs/README.md">Docs</a> ·
  <a href="https://tomosia-vietnam.github.io/activeadmin/">Website</a> ·
  <a href="ROADMAP.md">Roadmap</a> ·
  <a href="README.ja.md">日本語</a>
</p>

<p align="center">
  <img src="docs/images/panel-overview.jpg" alt="The panel on a desktop and on two phones" width="860">
</p>

## What is it?

You have database tables. Your team needs somewhere to read them, edit them,
and decide who may see what. activeadmin builds that place from a short
description in Rust, so you don't write a frontend or a set of CRUD screens.

It works with [Loco](https://loco.rs) or plain [axum](https://github.com/tokio-rs/axum),
and reads your [SeaORM](https://www.sea-ql.org/SeaORM/) entities.

## What you get

- **Lists.** Search, filters, scopes, sorting and editing in place. Export to CSV, XLSX or JSON, and import from CSV.
- **More than a table.** Show the same records as a kanban board, calendar, tree, timeline, map or grid.
- **Forms.** Validation, reactive fields, file uploads, rich text, image cropping, autosave and forms in steps.
- **Relations.** `belongs_to`, `has_many`, many-to-many and polymorphic references, with quick creation from the form.
- **Permissions.** Per resource, record, row and field, with optional tenant isolation. Sign in with your app's own sessions or SSO.
- **History and trash.** See who changed what, restore deleted records, and never lose an edit to someone else's save.
- **Dashboards.** Metrics with period comparisons, charts, tables and lists, from queries you write.
- **Actions.** Custom buttons for one record or many, with a form when they need input.
- **APIs.** A REST API with OpenAPI, webhooks, realtime updates and an MCP server.
- **Yours to shape.** Themes and branding, light and dark, keyboard shortcuts, custom pages, field components and plugins.

The [full list](docs/features.md) links each one to its page.

## Try it in a minute

No database, no setup. This runs a small shop panel with sample data:

```sh
git clone https://github.com/TOMOSIA-VIETNAM/activeadmin
cd activeadmin
cargo run -p activeadmin-demo
```

```
listening on http://127.0.0.1:5150/admin
```

Open that address. You land on a dashboard, with products, orders and customers in the menu:

<p align="center">
  <img src="docs/images/products-search.gif" alt="Searching the products list" width="760">
</p>

The code is in [`examples/demo`](examples/demo/src/main.rs).

## Add it to your app

In a Loco app created with the SaaS starter:

```sh
cargo install activeadmin-cli
cargo activeadmin install            # add the panel to the app
cargo activeadmin resource --all     # one resource for every table
ADMIN_EMAILS=you@example.com cargo loco start
```

Open `/admin` and sign in with that email. Not on Loco? [Getting started](docs/getting-started.md)
covers plain axum and doing it by hand.

## A resource is a few lines

```rust
Resource::new::<Entity, ActiveModel>("products", "Products")
    .field(Field::text("name").searchable().sortable())
    .field(Field::number("price").sortable())
    .field(Field::select("status", &[("draft", "Draft"), ("published", "Published")]).filterable())
    .field(Field::datetime("created_at").label("Created").sortable())
```

Mount it once:

```rust
Station::new("My App")
    .resource(products::resource())
    .authorize(is_admin)
    .mount(router, ctx)
```

Only the fields you declare can be read or written, and nobody gets in until
you say who may.

## Documentation

- [Getting started](docs/getting-started.md): your first resource, step by step.
- [Features](docs/features.md) and [all the docs](docs/README.md): one page per topic.
- [Production checklist](docs/features.md#before-deploying-to-production): read it before you deploy.
- Using a coding agent? Point it at [`llms.txt`](llms.txt) and the [skill](skills/activeadmin-resource/SKILL.md).

## Need help?

- Found a bug or want a feature? [Open an issue](https://github.com/TOMOSIA-VIETNAM/activeadmin/issues).
- Found a security problem? Read the [security policy](SECURITY.md) first.
- Want to work on activeadmin itself? Start with [CONVENTIONS.md](CONVENTIONS.md).

## Development

```sh
cargo test
```

`frontend/dist` is committed and embedded in the crate, but a pull request
leaves it alone: CI builds it after the merge. To work on the interface, run
the app on port 5150 and, in `frontend`, `npm install && npm run dev`.

## License

Copyright (c) 2026 tungnt1203.

Licensed under either the [MIT license](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option.

Unless you state otherwise, any contribution you submit for inclusion in this
project is licensed the same way, without any additional terms.
