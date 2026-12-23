# activeadmin

**English** | [日本語](README.ja.md)

An administration framework for Loco. Describe your tables in Rust and get a full
admin panel, without writing any frontend.

- Lists with search, including [a related record's name](docs/lists.md#search-everything), filters, [conditions a person adds](docs/lists.md#conditions-a-person-adds) and [counts beside each choice](docs/lists.md#how-many-each-choice-matches), scopes, sorting, automatic refresh, editing in place
  with [column summaries](docs/lists.md#column-summaries), [value distributions](docs/lists.md#column-distributions)
  and [export](docs/lists.md#export) as CSV, XLSX or JSON, with [column alignment](docs/lists.md#column-alignment-and-attributes) and [columns per scope](docs/lists.md#columns-per-scope)
- [Copyable field values](docs/fields.md#copying-a-field-value) on lists and record pages
- [Quick creation from a relation](docs/relations.md#quick-creation) adds records from a belongs-to field or a related list without leaving the page
- [Polymorphic references](docs/relations.md#polymorphic-belongs-to) select a resource type and record
- [Has-one panels](docs/relations.md#has-one) show and link to a single related record
- [Field discovery](docs/fields.md#discovering-fields) declares fields from SeaORM column metadata
- [Computed and related sorting](docs/fields.md#sorting-by-computed-and-related-values) orders rows in the database
- [Field options](docs/fields.md#options-for-booleans-text-dates-and-selects) configure calendars, booleans, HTML text, and enum choices
- [Array fields](docs/fields.md#arrays) display records in paged tables
- [Block builder](docs/fields.md#blocks) for content made of blocks of several types
- [Area fields](docs/fields.md#areas) draw and display GeoJSON boundaries
- [Location fields](docs/fields.md#locations) store coordinates and display maps
- [Computed record links](docs/fields.md#computed-record-links) lead to related records
- [Hidden inputs](docs/fields.md#hidden-inputs) submit values on create and edit forms
- [Field headings](docs/fields.md#field-headings) organize forms, record details, and list columns
- [Checkbox groups and lists](docs/fields.md#checkbox-groups-and-lists) for JSON values
- [Country fields](docs/fields.md#countries) with localized names and ISO codes
- [Avatars and Gravatar](docs/fields.md#avatars) from image URLs or email addresses
- [External image fields](docs/fields.md#external-images) in table and card lists, record pages and forms
- [Star ratings](docs/fields.md#star-ratings) in lists, record pages and forms
- Forms with validations, [nullable input](docs/fields.md#saving-empty-values-as-null), [field hints and autofill](docs/fields.md#field-hints-and-autofill), [reactive fields](docs/fields.md#reacting-to-another-field), relations, file uploads, [image cropping and focal points](docs/files-and-rich-text.md#cropping-and-aspect-ratio) and rich text
- Custom actions, changing or deleting many records at once, trash and history
- [Host-app sign-in](docs/getting-started.md#use-the-apps-own-sign-in) for cookie sessions and SSO
- Permissions per resource, per record, per row and per field, with optional [tenant isolation](docs/permissions.md#multiple-tenants), [signing in as someone else](docs/permissions.md#signing-in-as-someone-else) and [hidden record ids](docs/permissions.md#hidden-record-ids)
- Breadcrumbs for records, related records and custom pages
- [Custom page controls](docs/customization.md#resource-page-controls) for Index, Show and Edit
- [Embedded tables](docs/customization.md#embedded-tables) without the sidebar or header, for an iframe in the app
- [Resource clusters](docs/customization.md#resource-clusters) for shared menu entries, sub-navigation and URLs
- [Keyboard shortcuts](docs/customization.md#keyboard-shortcuts) for search, records, and menus
- [Panel themes and branding](docs/customization.md#appearance), including light, dark and system modes
- [Account profiles and staff roles](docs/customization.md#account-profiles-and-staff-roles)
- [Configuration status for maintainers](docs/customization.md#configuration-status)
- Dashboard metrics with period comparisons, line, area, column, stacked, pie and
  donut charts, tables and lists with [configurable refresh and caching](docs/customization.md#refresh-and-cache-dashboard-cards),
  [custom HTML and JavaScript cards](docs/customization.md#custom-dashboard-cards),
  [more than one dashboard](docs/customization.md#more-than-one-dashboard),
  [recent actions](docs/customization.md#my-recent-actions), [metric cards on resource pages](docs/customization.md#cards-on-resource-pages)
  [slots beside a resource's pages](docs/customization.md#slots),
  and custom pages and field components in any language

Related lists can [load on demand](docs/relations.md#load-related-lists-on-demand).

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

Use `Station::path("/backoffice")` to [mount at another path](docs/getting-started.md#mount-at-a-custom-path), or [mount several panels](docs/getting-started.md#mount-several-panels) in one app.

The [panel layout](docs/customization.md#panel-layout) has a resizable sidebar, configurable content width, and a back-to-top button.

Lists support [search by column](docs/lists.md#search-individual-columns).

`resource` reads the model in `src/models/_entities/` and writes
`src/admin/<table>.rs`, guessing each field from its column type. Edit that file
to change labels or options. For a `category_id` dropdown, add `category`
first. Columns that look secret (passwords, tokens) are left out.

To add it without the CLI, see [Set it up by hand](docs/getting-started.md#set-it-up-by-hand).

Resources can show descriptions and [link to public pages](docs/resources.md#resource-descriptions-and-public-pages).

Use `cargo activeadmin action publish --resource products` to scaffold
an action. The CLI also generates filters, scopes, cards, dashboard groups
and pages. See [CLI generators](docs/generators.md) for registration examples.

## Documentation

[Record heading details](docs/resources.md#record-heading-details) can show IDs,
timestamps and links on record pages.

For coding agents, use the [API map](llms.txt) and the
[activeadmin-resource skill](skills/activeadmin-resource/SKILL.md).
Copy the skill folder into your agent's skills directory to use it in a
Loco app. Keep its `assets/` folder with the instructions.

| Page | What's in it |
|---|---|
| [Getting started](docs/getting-started.md) | Install the panel, describe the first resource and [share data within a request](docs/getting-started.md#share-data-within-a-request). Tables keyed by [several columns](docs/getting-started.md#composite-keys). |
| [Resources](docs/resources.md) | Titles, [cover images and avatars](docs/resources.md#cover-images-and-avatars), [array and HTTP data sources](docs/resources.md#resources-without-a-table), [record types on a shared table](docs/resources.md#record-types-on-a-shared-table), [panels and lazy tabs](docs/resources.md#panels-and-tabs), [resource colors and shortcuts](docs/resources.md#resource-colors-and-shortcuts), and [editor links](docs/resources.md#open-the-resource-in-your-editor). |
| [Fields](docs/fields.md) | Field types, their options, validations and computed values. |
| [Relations](docs/relations.md) | `belongs_to`, [nested record pages](docs/relations.md#open-records-under-their-parent), nested forms, many-to-many tables, link callbacks, and [association permissions](docs/relations.md#association-permissions). |
| [Media library](docs/media-library.md) | Manage reusable uploads in an authorized resource with previews and downloads. |
| [Files and rich text](docs/files-and-rich-text.md) | Upload limits, image cropping, direct uploads to object storage, formatted text and pictures. |
| [Kanban](docs/lists.md#kanban-board) | Group list records into status columns and move them using the panel's edit permissions. |
| [Tree view](docs/lists.md#tree-view) | Show nested records as a tree, move them by drag and drop or from a menu, and pick a parent from an indented dropdown. |
| [Calendar](docs/lists.md#calendar-view) | Browse dated records by month or week with the same access rules and filters as the resource list. |
| [Lists and search](docs/lists.md) | Search, [an external search engine](docs/lists.md#use-a-search-engine), filters, scopes, grid, map, custom layouts, [timeline](docs/lists.md#timeline), [split view](docs/lists.md#split-view), [expandable rows](docs/lists.md#expand-rows), [row grouping](docs/lists.md#group-rows), [infinite scrolling](docs/lists.md#load-more-instead-of-pages), [cursor pagination](docs/lists.md#cursor-pagination), [list loading](docs/lists.md#list-loading-and-association-queries), [row colors](docs/lists.md#row-colors), [record previews](docs/lists.md#record-previews), [manual ordering](docs/lists.md#manual-record-ordering), and export. |
| [CSV import](docs/lists.md#import-records-from-csv) | Map columns, preview validation errors and create records through the panel writer. |
| [Forms](docs/forms.md) | Record forms, [autosave](docs/forms.md#autosave), [forms in steps](docs/forms.md#steps) and [standalone page forms](docs/forms.md#standalone-page-forms) with validation, prefill and subnavigation. |
| [Actions and bulk changes](docs/actions.md) | [Multi-step inputs](docs/actions.md#multi-step-actions-and-inputs), [related lists and action links](docs/actions.md#run-from-a-related-list-or-link), [icons and groups](docs/actions.md#action-icons-and-groups), [feedback](docs/actions.md#action-feedback), background jobs and bulk changes. |
| [Hooks, trash and history](docs/records.md) | Run code around changes, check dependencies before deletion, undo deleting, and see who did what. |
| [Record collaboration](docs/records.md#record-comments-and-timeline) | Post comments and read record history in one authorized timeline. |
| [Webhooks](docs/webhooks.md) | Tell other systems about created, changed and deleted records, with Standard Webhooks signatures, retries and a delivery log. |
| [Realtime updates](docs/realtime.md) | Open lists, record pages and Edit forms say when someone else changes a record, without reloading. |
| [Permissions](docs/permissions.md) | Who gets in, with [roles kept in the database](docs/permissions.md#roles-in-the-database) and a [second step](docs/permissions.md#two-step-sign-in) if you like, [signing in as someone else](docs/permissions.md#signing-in-as-someone-else), [hidden record ids](docs/permissions.md#hidden-record-ids), and which records and fields they see. |
| [Developer tools](docs/developer-tools.md) | For developers: every column of a record as JSON with secrets masked, the columns no field declares, and a reference of the resources. |
| [Record CLI](docs/rest-api.md#command-line-client) | List, read, create, update and delete records from a terminal or script. |
| [Notifications](docs/notifications.md) | Deliver persistent notices to the panel inbox from app code. |
| [Assistant](docs/assistant.md) | Let staff ask a host-provided model about records they may read. |
| [MCP server](docs/mcp.md) | Let a local MCP client work with records through a scoped REST credential. |
| [REST API](docs/rest-api.md) | Expose resource CRUD with scoped bearer credentials and OpenAPI. |
| [Your own UI](docs/customization.md) | A dashboard with [card layout](docs/customization.md#card-layout), your own pages, a [menu](docs/customization.md#menu), field components, [custom styles](docs/customization.md#custom-styles) and a [strict Content Security Policy](docs/customization.md#a-strict-content-security-policy). |
| [Languages](docs/languages.md) | Translate labels, plural messages and date pickers, with right-to-left layouts for Arabic and Hebrew. |

The [form guide](docs/forms.md#after-saving) covers save destinations and
creating records one after another.

[Getting started](docs/getting-started.md) adds the panel to a Loco app and shows the first resource.

## Before deploying to production

- Restrict panel sign-in with `Station::authorize`. Review who can read,
  create, update and delete each resource. Use explicit resource authorization
  or staff roles to deny access unless it has been granted.
  [Permissions](docs/permissions.md)
- Define row rules for records limited to specific users or tenants. Test
  access with accounts on both sides of each boundary.
  [Row rules](docs/permissions.md#rows-per-user) and [tenant isolation](docs/permissions.md#multiple-tenants)
- Configure upload storage in the host app. Keep upload paths or buckets out
  of the web server's public files and isolate tenant data in storage.
  Verify the deployed storage credentials grant access only where needed.
  [Files](docs/files-and-rich-text.md#files)
- Require HTTPS at the host or reverse proxy and verify redirects and the
  `Secure` attribute on host app session cookies. Configure
  [Station's Content Security Policy](docs/customization.md#a-strict-content-security-policy)
  and review each allowed source.
- Use `Field::rich_text(...).pictures()` only for images that may be public.
  Anyone with the URL can view the picture without signing in.
  [Rich-text pictures](docs/files-and-rich-text.md#pictures)

Maintainers can review the [Security overview](docs/customization.md#configuration-status)
in the panel. See the [security policy](SECURITY.md) for private reporting and
published fixes.

## Plugins

Install reusable field renderers, list views, menu entries, and styles from
another crate with `Station::plugin`. See the
[plugin guide and example crate](docs/plugins.md).

## Using icons

Use `.icon(Icon::heroicon("cube"))` on a resource, menu item, action, or custom
filter. Import `activeadmin::Icon` and choose a name from
[Heroicons 24px Outline](https://github.com/tailwindlabs/heroicons/tree/v2.2.0/optimized/24/outline).
The panel ships the SVGs, and `Station::mount` reports unknown Heroicons.
Existing values such as `.icon("📦")`, built-in icon names, and app-served SVG
paths work with the same builders.

## Testing an action

Enable Station's `testing` feature in your app's dev-dependency. With
your Loco test context, configured panel, and a product fixture:

```rust
use activeadmin::testing::{ActionRequest, Client};

let admin = Client::mount(station, &ctx)?.as_user("admin-pid");
let (status, result) = admin.action("products", "publish", ActionRequest {
    ids: &[product_id.into()],
    ..ActionRequest::default()
}).await?;
assert!(status.is_success(), "{result}");
```

See [Testing the panel](docs/testing.md) for list and create requests, action
inputs, and authentication setup.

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
