# stationmaster

**English** | [日本語](README.ja.md)

A declarative admin panel for [Loco](https://loco.rs), in the spirit of Rails'
Avo. Describe your tables in Rust and get an admin panel at `/admin`, without
writing any frontend.

![A dashboard with metric cards and charts](docs/images/dashboard.jpg)

| Lists | Records |
|---|---|
| ![A products list with tabs, search, filters and column summaries](docs/images/list.jpg) | ![A product's record page with sections and a side panel](docs/images/record.jpg) |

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

To add it without the CLI, see [Set it up by hand](docs/getting-started.md#set-it-up-by-hand).
The CLI also generates actions, filters, scopes, cards, dashboard groups and
pages, for example `cargo stationmaster action publish --resource products`.
See [CLI generators](docs/generators.md) for registration examples.

## What you get

**Lists**
- Search (including [a related record's name](docs/lists.md#search-everything) and [individual columns](docs/lists.md#search-individual-columns)), filters, [conditions a person adds](docs/lists.md#conditions-a-person-adds), scopes, sorting, automatic refresh and editing in place
- [Column summaries](docs/lists.md#column-summaries), [value distributions](docs/lists.md#column-distributions) and [export](docs/lists.md#export) as CSV, XLSX or JSON
- Table, card, grid and map layouts, [row colors](docs/lists.md#row-colors), [record previews](docs/lists.md#record-previews) and [manual ordering](docs/lists.md#manual-record-ordering)

**Forms and fields**
- Validations, [nullable input](docs/fields.md#saving-empty-values-as-null), [hints and autofill](docs/fields.md#field-hints-and-autofill), [reactive fields](docs/fields.md#reacting-to-another-field), file uploads and rich text
- Many field types: dates, enums, [arrays](docs/fields.md#arrays), [GeoJSON areas](docs/fields.md#areas), [locations on a map](docs/fields.md#locations), [countries](docs/fields.md#countries), [avatars](docs/fields.md#avatars), [external images](docs/fields.md#external-images), [star ratings](docs/fields.md#star-ratings) and more
- [Field discovery](docs/fields.md#discovering-fields) from SeaORM column metadata, [computed and related sorting](docs/fields.md#sorting-by-computed-and-related-values) done in the database, and [copyable values](docs/fields.md#copying-a-field-value)

**Relations**
- `belongs_to`, [polymorphic references](docs/relations.md#polymorphic-belongs-to), [has-one panels](docs/relations.md#has-one), nested forms and many-to-many tables
- [Quick creation](docs/relations.md#quick-creation) of related records from a form, and related lists that [load on demand](docs/relations.md#load-related-lists-on-demand)

**Actions and records**
- Custom actions, changing or deleting many records at once, trash and history
- [Record heading details](docs/resources.md#record-heading-details) such as IDs, timestamps and links, and breadcrumbs for records and custom pages

**Permissions**
- Per resource, per record, per row and per field, with [roles kept in the database](docs/permissions.md#roles-in-the-database) and an optional [second sign-in step](docs/permissions.md#two-step-sign-in)

**Dashboards**
- Metrics with period comparisons, line, area, column, stacked, pie and donut charts, tables and lists
- [Configurable refresh and caching](docs/customization.md#refresh-and-cache-dashboard-cards), [more than one dashboard](docs/customization.md#more-than-one-dashboard), [recent actions](docs/customization.md#my-recent-actions) and [cards on resource pages](docs/customization.md#cards-on-resource-pages)

**Customization**
- Your own pages and field components in any language, [slots](docs/customization.md#slots) beside a resource's pages, [custom styles](docs/customization.md#custom-styles), and [resource descriptions and public page links](docs/resources.md#resource-descriptions-and-public-pages)
- A [configuration status](docs/customization.md#configuration-status) page for maintainers, and translations of every label and message

## Documentation

| Page | What's in it |
|---|---|
| [Getting started](docs/getting-started.md) | Install the panel and describe the first resource. |
| [Resources](docs/resources.md) | Titles, order, layout, section navigation, the menu and [editor links](docs/resources.md#open-the-resource-in-your-editor). |
| [Fields](docs/fields.md) | Field types, their options, validations and computed values. |
| [Relations](docs/relations.md) | `belongs_to`, nested forms, many-to-many tables, link callbacks, and [association permissions](docs/relations.md#association-permissions). |
| [Files and rich text](docs/files-and-rich-text.md) | Uploads, their limits, formatted text and pictures. |
| [Lists and search](docs/lists.md) | Search, filters, scopes, grid, map, custom layouts, row colors, previews, manual ordering and export. |
| [Forms](docs/forms.md) | Saving, [save destinations](docs/forms.md#after-saving), duplicating, prefilling and edit conflicts. |
| [Actions and bulk changes](docs/actions.md) | [Action icons and groups](docs/actions.md#action-icons-and-groups), [feedback](docs/actions.md#action-feedback), background jobs and bulk changes. |
| [Hooks, trash and history](docs/records.md) | Run code around changes, check dependencies before deletion, undo deleting, and see who did what. |
| [Permissions](docs/permissions.md) | Who gets in, and which records and fields they see. |
| [Your own UI](docs/customization.md) | Dashboards, [card layout](docs/customization.md#card-layout), custom pages, the [menu](docs/customization.md#menu), field components and a [strict Content Security Policy](docs/customization.md#a-strict-content-security-policy). |
| [Languages](docs/languages.md) | Translate labels, messages and per-resource save and delete notices. |
| [Testing the panel](docs/testing.md) | Test actions, list and create requests, and authentication setup. |

For coding agents, use the [API map](llms.txt) and the
[stationmaster-resource skill](skills/stationmaster-resource/SKILL.md).
Copy the skill folder into your agent's skills directory to use it in a
Loco app. Keep its `assets/` folder with the instructions.

## Testing an action

Enable Stationmaster's `testing` feature in your app's dev-dependency. With
your Loco test context, configured panel, and a product fixture:

```rust
use stationmaster::testing::{ActionRequest, Client};

let admin = Client::mount(station, &ctx)?.as_user("admin-pid");
let (status, result) = admin.action("products", "publish", ActionRequest {
    ids: &[product_id.into()],
    ..ActionRequest::default()
}).await?;
assert!(status.is_success(), "{result}");
```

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
