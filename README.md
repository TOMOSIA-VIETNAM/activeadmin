<p align="center">
  <img src="website/assets/logo.svg" alt="" width="80" height="80">
</p>

<h1 align="center">activeadmin</h1>

<h3 align="center">An admin panel for Rust apps.</h3>

<p align="center">
  Describe your tables. Get lists, forms, permissions and history at <code>/admin</code>.
</p>

<p align="center">
  <a href="https://github.com/TOMOSIA-VIETNAM/activeadmin/actions/workflows/ci.yml"><img src="https://github.com/TOMOSIA-VIETNAM/activeadmin/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://crates.io/crates/activeadmin"><img src="https://img.shields.io/crates/v/activeadmin.svg" alt="Crates.io"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License"></a>
</p>

<p align="center">
  <a href="docs/getting-started.md">Get started</a> ·
  <a href="https://activeadmin-demo-0713.onrender.com/">Live demo</a> ·
  <a href="docs/README.md">Docs</a> ·
  <a href="https://activeadmin.netlify.app/">Website</a> ·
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

## Quick start

In a Loco app created with the SaaS starter:

```sh
cargo install activeadmin-cli
cargo activeadmin install            # add the panel to the app
cargo activeadmin resource --all     # one resource for every table
ADMIN_EMAILS=you@example.com cargo loco start
```

Open `/admin` and sign in with that email. Not on Loco? [Getting started](docs/getting-started.md)
covers plain axum and doing it by hand.

## Using an AI agent

Paste this into Claude Code, Cursor or another coding agent, with your task at the end:

```text
Read https://activeadmin.netlify.app/llms.txt and follow it. Then add an admin panel for my products table.
```

## Documentation

- [Getting started](docs/getting-started.md): your first resource, step by step.
- [Features](docs/features.md) and [all the docs](docs/README.md): one page per topic.
- [Demo app](examples/demo/src/main.rs): `cargo run -p activeadmin-demo`, then open <http://127.0.0.1:5150/admin>.
- [Production checklist](docs/features.md#before-deploying-to-production): read it before you deploy.

## Need help?

- Found a bug or want a feature? [Open an issue](https://github.com/TOMOSIA-VIETNAM/activeadmin/issues).
- Found a security problem? Read the [security policy](SECURITY.md) first.
- Want to work on activeadmin itself? Start with [CONVENTIONS.md](CONVENTIONS.md).

## Development

```sh
cargo test
```

`activeadmin-ui/frontend/dist` is committed and embedded in the crate, but a pull request
leaves it alone: CI builds it after the merge. To work on the interface, run
the app on port 5150 and, in `activeadmin-ui/frontend`, `npm install && npm run dev`.

## License

Copyright (c) 2026 tungnt1203.

Licensed under the [MIT license](LICENSE).

Unless you state otherwise, any contribution you submit for inclusion in this
project is licensed the same way, without any additional terms.
