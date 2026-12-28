# Conventions

## API

- **A resource is one admin page, not one table.** Several resources may share a
  table. Their names must be unique.
- **Declare what is shown.** Only declared fields can be read in forms or
  written. The CLI may guess; the library doesn't add fields by itself.
- **Infer what is harmless to get wrong.** Labels come from column names,
  `required` from `NOT NULL`, number limits from the column type. Each can be
  overridden.
- **Declare what can't be known.** `select` choices and `belongs_to` targets.
- **Builder style.** `Field::kind(key)` followed by modifiers.
- **Closed by default.** Without a rule that allows something, it's refused.
- **Fail at boot.** A wrong declaration stops `mount`, not a later request.

## Code

- `resource/` knows nothing about HTTP, `web/` only reads requests and shapes
  responses, database access goes through `repo.rs`.
- Inside `resource/`, code sits with what it's about: `field/` (kinds,
  validation, uploads, rich text), `list/` (filters, scopes, paging, export),
  `relations/` (foreign keys, many-to-many) and `access/` (who may reach what).
- **The core doesn't depend on the optional features.** `resource/`, `write/`
  and `repo/` know nothing of history, versions, saved views, edit locks, MFA
  or HTTP. `callout` and `card` are display parts of the core. A feature that
  keeps records in the app's table declares it once as a `TableSpec` (`repo/table.rs`);
  `mount` checks every such table the same way. What `mount` checks of a
  feature (such as `lockable` needing `ActiveAdmin::locks`) sits with the
  feature; `active_admin/declarations.rs` keeps the order the checks run in and
  the rules no one feature owns.
- Records are created, edited and deleted only through `write/`, which checks
  permissions, rows and fields, runs hooks and keeps the history. A new way of
  changing records calls it; it doesn't repeat those steps.
- Bad input is a 422 naming the field, never a 500.
- Text shown to users goes through i18n. `en.yml` and `vi.yml` have the same
  keys.
- A new field kind comes with its constructor, validation, interface and tests.
  What it can do (`unique`, inline editing, search, a JSON column, being in a
  repeater...) is decided in `resource/field/kind.rs`, and how it is filtered in
  `resource/list/filter.rs`: both are exhaustive matches, so a new kind won't
  compile until it has been decided there.
- How to use a feature is written in `docs/`, on the page it belongs to. The
  README only introduces the panel and points there.
- `activeadmin-ui/frontend/dist` is committed, because the crate embeds it and apps using the
  crate don't need Node. While the project is in development nothing builds it
  for you: run `npm run build` in `activeadmin-ui/frontend` and commit the result before a
  release (or when a change needs to be seen by an app that uses the crate). Its
  files have no hash in their names, so a build touches only the files a change
  touches. To see a change meanwhile, run `npm run dev` in `activeadmin-ui/frontend` (it
  proxies to the app on :5150).
- Logic in the UI that can be kept apart from React has tests beside it, run
  with `npm test` in `activeadmin-ui/frontend` (Node 22.18 or newer).
- `activeadmin-ui/frontend/src` is laid out by what code is for: `app/` (shell, routing, menus),
  `pages/` (login, error and custom pages), `api/` (server calls), `features/`
  (`list`, `record`, `actions`, `dashboard`), `fields/` (`inputs`, `shown`,
  `widgets` and `values` for the logic of each kind), `components/` (shared UI)
  and `lib/` (shared helpers: dates, i18n, icons, markdown). A test sits next to
  the file it covers.
