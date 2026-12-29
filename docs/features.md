# Features and reference

Everything the panel does, with a link to the page that explains each part.
New here? Start with the [README](../README.md) and
[Getting started](getting-started.md).

## What you get

- **Lists:** search (including [a related record's name](search-and-filters.md#search-everything)), [filters](search-and-filters.md#filters), scopes, sorting, editing in place, [copyable values](fields.md#copying-a-field-value), [column summaries](lists.md#column-summaries), [export](import-export.md#export) as CSV, XLSX or JSON, and [CSV import](import-export.md#import-records-from-csv). Besides the table: [Kanban](views.md#kanban-board), [calendar](views.md#calendar-view), [tree](views.md#tree-view), [timeline](views.md#timeline), [split view](views.md#split-view), grid and map.
- **Forms:** validations, [reactive fields](field-rules.md#reacting-to-another-field), relations, file uploads, rich text, [image cropping](files-and-rich-text.md#cropping-and-aspect-ratio), [autosave](forms.md#autosave) and [forms in steps](forms.md#steps).
- **Fields:** text, numbers, dates, money, selects, tags, JSON, [blocks](repeaters-and-blocks.md#blocks), [locations](value-fields.md#locations), [areas](value-fields.md#areas), [countries](choice-fields.md#countries), [avatars](value-fields.md#avatars), [star ratings](value-fields.md#star-ratings) and your own components. [Field discovery](fields.md#discovering-fields) reads them from your SeaORM columns.
- **Relations:** `belongs_to`, `has_many`, many-to-many, [polymorphic references](relations.md#polymorphic-belongs-to), [has-one panels](relations.md#has-one) and [quick creation](relations.md#quick-creation) without leaving the page.
- **Actions and history:** custom actions, changing or deleting many records at once, trash, and who changed what.
- **Access:** sign in with [the app's own sessions or SSO](getting-started.md#use-the-apps-own-sign-in). Permissions per resource, record, row and field, with optional [tenant isolation](permissions.md#multiple-tenants), [signing in as someone else](permissions.md#signing-in-as-someone-else) and [hidden record ids](permissions.md#hidden-record-ids).
- **Dashboards:** metrics with period comparisons, charts, tables and lists, [more than one dashboard](dashboard.md#more-than-one-dashboard) and [custom cards](dashboard.md#custom-dashboard-cards).
- **Your own look:** [themes and branding](customization.md#appearance) with light, dark and system modes, [keyboard shortcuts](customization.md#keyboard-shortcuts), a [configurable menu](customization.md#menu), [resource clusters](customization.md#resource-clusters), [embedded tables](customization.md#embedded-tables) for an iframe, custom pages, [account profiles and staff roles](customization.md#account-profiles-and-staff-roles) and a [configuration status page](customization.md#configuration-status) for maintainers.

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

Next:

- Use `ActiveAdmin::path("/backoffice")` to [mount at another path](getting-started.md#mount-at-a-custom-path), or [mount several panels](getting-started.md#mount-several-panels) in one app.
- To add the panel without the CLI, see [Set it up by hand](getting-started.md#set-it-up-by-hand). Without Loco, see [Getting started](getting-started.md).
- Run `cargo activeadmin action publish --resource products` to scaffold an action. The CLI also generates filters, scopes, cards, dashboard groups and pages. See [CLI generators](generators.md).

## Documentation

| Page | What's in it |
|---|---|
| [Getting started](getting-started.md) | Install the panel, describe the first resource and [share data within a request](getting-started.md#share-data-within-a-request). Tables keyed by [several columns](getting-started.md#composite-keys). |
| [Resources](resources.md) | Titles, [cover images and avatars](resources.md#cover-images-and-avatars), [array and HTTP data sources](resources.md#resources-without-a-table), [record types on a shared table](resources.md#record-types-on-a-shared-table), [panels and lazy tabs](resources.md#panels-and-tabs), [resource colors and shortcuts](resources.md#resource-colors-and-shortcuts), and [editor links](resources.md#open-the-resource-in-your-editor). |
| [Fields](fields.md) | Field types, common options, how a field looks, sorting and discovery. |
| [Choices](choice-fields.md) | Selects, radio buttons, checkboxes, countries, states and tags. |
| [Values](value-fields.md) | Numbers, money, dates, text, structured data, images and places. |
| [Repeaters and blocks](repeaters-and-blocks.md) | Lists of items inside one record. |
| [Rules and validation](field-rules.md) | Validations, reactive fields and computed values. |
| [Relations](relations.md) | `belongs_to`, [nested record pages](relations.md#open-records-under-their-parent), nested forms, many-to-many tables, link callbacks, and [association permissions](relations.md#association-permissions). |
| [Media library](media-library.md) | Manage reusable uploads in an authorized resource with previews and downloads. |
| [Files and rich text](files-and-rich-text.md) | Upload limits, image cropping, direct uploads to object storage, formatted text and pictures. |
| [Kanban](views.md#kanban-board) | Group list records into status columns and move them using the panel's edit permissions. |
| [Tree view](views.md#tree-view) | Show nested records as a tree, move them by drag and drop or from a menu, and pick a parent from an indented dropdown. |
| [Calendar](views.md#calendar-view) | Browse dated records by month or week with the same access rules and filters as the resource list. |
| [Lists](lists.md) | [Expandable rows](lists.md#expand-rows), [row grouping](lists.md#group-rows), [infinite scrolling](lists.md#load-more-instead-of-pages), [cursor pagination](lists.md#cursor-pagination), [list loading](lists.md#list-loading-and-association-queries), [row colors](lists.md#row-colors), [record previews](lists.md#record-previews) and [manual ordering](lists.md#manual-record-ordering). |
| [Search and filters](search-and-filters.md) | Search, [an external search engine](search-and-filters.md#use-a-search-engine), filters and scopes. |
| [Views](views.md) | Grid, map, custom layouts, [timeline](views.md#timeline) and [split view](views.md#split-view). |
| [Import and export](import-export.md) | [Export](import-export.md#export), and [CSV import](import-export.md#import-records-from-csv): map columns, preview validation errors and create records through the panel writer. |
| [Forms](forms.md) | Record forms, [autosave](forms.md#autosave), [forms in steps](forms.md#steps) and [standalone page forms](forms.md#standalone-page-forms) with validation, prefill and subnavigation. |
| [Actions and bulk changes](actions.md) | [Multi-step inputs](actions.md#multi-step-actions-and-inputs), [related lists and action links](actions.md#run-from-a-related-list-or-link), [icons and groups](actions.md#action-icons-and-groups), [feedback](actions.md#action-feedback), background jobs and bulk changes. |
| [Hooks, trash and history](records.md) | Run code around changes, check dependencies before deletion, undo deleting, and see who did what. |
| [Record collaboration](records.md#record-comments-and-timeline) | Post comments and read record history in one authorized timeline. |
| [Webhooks](webhooks.md) | Tell other systems about created, changed and deleted records, with Standard Webhooks signatures, retries and a delivery log. |
| [Realtime updates](realtime.md) | Open lists, record pages and Edit forms say when someone else changes a record, without reloading. |
| [Permissions](permissions.md) | Who gets in, with [roles kept in the database](permissions.md#roles-in-the-database) and a [second step](permissions.md#two-step-sign-in) if you like, [signing in as someone else](permissions.md#signing-in-as-someone-else), [hidden record ids](permissions.md#hidden-record-ids), and which records and fields they see. |
| [Developer tools](developer-tools.md) | For developers: every column of a record as JSON with secrets masked, the columns no field declares, and a reference of the resources. |
| [Record CLI](rest-api.md#command-line-client) | List, read, create, update and delete records from a terminal or script. |
| [Notifications](notifications.md) | Deliver persistent notices to the panel inbox from app code. |
| [Assistant](assistant.md) | Let staff ask a host-provided model about records they may read. |
| [MCP server](mcp.md) | Let a local MCP client work with records through a scoped REST credential. |
| [REST API](rest-api.md) | Expose resource CRUD with scoped bearer credentials and OpenAPI. |
| [Dashboard](dashboard.md) | Metrics, charts and custom cards, with [card layout](dashboard.md#card-layout). |
| [Your own UI](customization.md) | Your own pages, a [menu](customization.md#menu), field components, [custom styles](customization.md#custom-styles) and a [strict Content Security Policy](customization.md#a-strict-content-security-policy). |
| [Languages](languages.md) | Translate labels, plural messages and date pickers, with right-to-left layouts for Arabic and Hebrew. |

Related lists can [load on demand](relations.md#load-related-lists-on-demand), and [record heading details](resources.md#record-heading-details) can show IDs, timestamps and links on record pages. The [form guide](forms.md#after-saving) covers save destinations and creating records one after another.

For coding agents, give them <https://activeadmin.netlify.app/llms.txt>: it says
how to work with the panel and which page to read for each task. There is also an
[activeadmin-resource skill](../skills/activeadmin-resource/SKILL.md).
Copy the skill folder into your agent's skills directory to use it in a
Loco app. Keep its `assets/` folder with the instructions.

## Before deploying to production

- Restrict panel sign-in with `ActiveAdmin::authorize`. Review who can read,
  create, update and delete each resource. Use explicit resource authorization
  or staff roles to deny access unless it has been granted.
  [Permissions](permissions.md)
- Define row rules for records limited to specific users or tenants. Test
  access with accounts on both sides of each boundary.
  [Row rules](permissions.md#rows-per-user) and [tenant isolation](permissions.md#multiple-tenants)
- Configure upload storage in the host app. Keep upload paths or buckets out
  of the web server's public files and isolate tenant data in storage.
  Verify the deployed storage credentials grant access only where needed.
  [Files](files-and-rich-text.md#files)
- Require HTTPS at the host or reverse proxy and verify redirects and the
  `Secure` attribute on host app session cookies. Configure
  [ActiveAdmin's Content Security Policy](customization.md#a-strict-content-security-policy)
  and review each allowed source.
- Use `Field::rich_text(...).pictures()` only for images that may be public.
  Anyone with the URL can view the picture without signing in.
  [Rich-text pictures](files-and-rich-text.md#pictures)

Maintainers can review the [Security overview](customization.md#configuration-status)
in the panel. See the [security policy](../SECURITY.md) for private reporting and
published fixes.

## Plugins

Install reusable field renderers, list views, menu entries, and styles from
another crate with `ActiveAdmin::plugin`. See the
[plugin guide and example crate](plugins.md).

## Using icons

Use `.icon(Icon::heroicon("cube"))` on a resource, menu item, action, or custom
filter. Import `activeadmin::Icon` and choose a name from
[Heroicons 24px Outline](https://github.com/tailwindlabs/heroicons/tree/v2.2.0/optimized/24/outline).
The panel ships the SVGs, and `ActiveAdmin::mount` reports unknown Heroicons.
Existing values such as `.icon("📦")`, built-in icon names, and app-served SVG
paths work with the same builders.

## Testing an action

Enable ActiveAdmin's `testing` feature in your app's dev-dependency. With
your Loco test context, configured panel, and a product fixture:

```rust
use activeadmin::testing::{ActionRequest, Client};

let admin = Client::mount(active_admin, &ctx)?.as_user("admin-pid");
let (status, result) = admin.action("products", "publish", ActionRequest {
    ids: &[product_id.into()],
    ..ActionRequest::default()
}).await?;
assert!(status.is_success(), "{result}");
```

See [Testing the panel](testing.md) for list and create requests, action
inputs, and authentication setup.
