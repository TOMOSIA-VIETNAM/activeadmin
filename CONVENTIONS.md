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
- `frontend/dist` is built by CI after a merge (`.github/workflows/dist.yml`), not
  by whoever edits `frontend/src`, and a pull request that carries it fails CI:
  two builds always collided. Its files have no hash in their names, so a build
  touches only the files a change touches. To see a change, run `npm run dev` in
  `frontend` (it proxies to the app on :5150), or `npm run build` and the app,
  and leave `frontend/dist` out of the commit. Before a release, check that the
  last commit on main touching `frontend/` has its build after it.
- Logic in the UI that can be kept apart from React has tests beside it, run
  with `npm test` in `frontend` (Node 22.18 or newer).
- `frontend/src` is laid out by what code is for: `app/` (shell, routing, menus),
  `pages/` (login, error and custom pages), `api/` (server calls), `features/`
  (`list`, `record`, `actions`, `dashboard`), `fields/` (`inputs`, `shown`,
  `widgets` and `values` for the logic of each kind), `components/` (shared UI)
  and `lib/` (shared helpers: dates, i18n, icons, markdown). A test sits next to
  the file it covers.
