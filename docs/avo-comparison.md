# ActiveAdmin compared with Avo

Read from the Avo 4.0 documentation and pricing page in December 2026, and
checked against this code. "Paid" means Avo sells it as an add-on.

## What matches

CRUD, search, sorting, filters (including custom ones), scopes, `belongs_to`,
`has_many`, many-to-many, computed fields, validations, custom actions with
forms, panels and tabs, file uploads, rich text, CSV export, history, dashboard
cards, menu groups, per-resource permissions, per-user row limits, translations,
custom field components, generators.

## Gaps that stop real use

None known. Row rules, searchable pickers, adding related records and save
hooks closed the ones found.

## Gaps that limit what can be built

| Gap | Today | Avo |
|---|---|---|
| Primary keys | An `id` column (integer, UUID or string) or a composite key; nothing can point at a composite key | Any, including slugs |
| Custom pages | Scripted pages and native forms with one level of subnavigation | Custom tools and form pages |
| Display formatting | Only by writing a JavaScript component | `format_using` in Ruby |

## Gaps in convenience

- Search across all resources at once (paid in Avo)
- Warn before leaving a form with unsaved changes
- Dark mode

## REST API decision

ActiveAdmin ships an opt-in [REST API v1](rest-api.md) with resource CRUD,
operation grants per bearer token, and an OpenAPI document scoped to the
caller. The endpoints reuse the panel's resource permissions, row rules,
field visibility, validations, and write hooks. The host application owns
credential issuance, verification, storage, expiry, and revocation. The
initial scope leaves token administration to the host.

[Avo](https://docs.avohq.io/4.0/rest-api.html) sells REST API access as an
add-on to its LGPL-3.0 core and includes a panel for token administration.
[Django REST Framework](https://github.com/encode/django-rest-framework)
(BSD-3-Clause) provides a useful reference for applying queryset limits to
lists as well as checking permissions on individual records.
[Utoipa](https://github.com/juhaku/utoipa) (MIT or Apache-2.0) supports
compile-time OpenAPI declarations. ActiveAdmin builds the document at
request time because grants and field visibility depend on the caller.

### Command-line client

ActiveAdmin ships a [record CLI](rest-api.md#command-line-client) in the
existing `cargo activeadmin` binary. It provides CRUD, single-page listing and
OpenAPI export as JSON using the same bearer credentials and REST policy checks.
The host continues to manage credentials and configure REST resources.

[Avo's client](https://docs.avohq.io/4.0/cli.html) bundles resource discovery,
table output and local login with its CLI add-on. [GitHub CLI](https://github.com/cli/cli)
(MIT) accepts JSON files and stdin and exposes raw API output for scripts.
[HTTPie CLI](https://github.com/httpie/cli) (BSD-3-Clause) offers general-purpose
HTTP commands, formatting and persistent sessions. ActiveAdmin uses typed record
commands with JSON input and output for scripting. Its transport
uses [Reqwest](https://github.com/seanmonstar/reqwest) (MIT or Apache-2.0).

### MCP server

ActiveAdmin ships a [local MCP server](mcp.md) in the existing CLI. Tool
discovery comes from the current user's OpenAPI document. Record calls go
through REST v1 so the same credential scope, tenant membership, row rules,
field visibility, and write hooks apply. The host manages token lifecycle and
can apply its existing request limits and record history. The server is
read-only unless started with `--allow-writes`.

[Avo](https://docs.avohq.io/4.0/mcp.html) sells a remote MCP add-on with an
in-panel OAuth consent flow, connection logs and rate limits. The
[GitHub MCP Server](https://github.com/github/github-mcp-server) (MIT) also
supports local stdio mode with a scoped credential and a read-only tool set.
ActiveAdmin uses stdio from the [Rust MCP SDK](https://github.com/modelcontextprotocol/rust-sdk)
(Apache-2.0) to reuse the host's existing REST integration. Browser consent
and a remotely hosted MCP endpoint are outside this scope.

## Panel assistant decision

ActiveAdmin ships an opt-in [read-only assistant](assistant.md) on authenticated
panel pages. Users can attach a bounded snapshot of the current record or the
resource's default list. ActiveAdmin derives it through existing resource
permissions, row rules, and field visibility. The host supplies the model
callback and chooses the data provider. Writes, action execution, file reading,
and durable chat history are outside the initial scope.

[Avo AI](https://docs.avohq.io/4.0/ai.html) is a paid add-on with provider
integrations, data tools, confirmed writes and an audit trail. [Vanna](https://github.com/vanna-ai/vanna)
(MIT) combines a web component with a user-aware text-to-SQL backend.
[assistant-ui](https://github.com/assistant-ui/assistant-ui) (MIT) supplies
React components and a runtime for streaming and rich chat. ActiveAdmin reuses
its existing panel dialog and query pipeline. A host callback consumes plain
text and a policy-filtered snapshot, keeping provider state in the app and
record selection in the panel.

## Notification inbox decision

ActiveAdmin ships an opt-in [notification inbox](notifications.md) stored in a
table owned by the host. It provides a bell with unread counts, severity,
read state, a link to an authorized record, and expiration with an app-operated
cleanup job. The browser polls while visible and refreshes the inbox on
demand. The app sends notifications from actions, save hooks and jobs.

[Avo notifications](https://docs.avohq.io/4.0/notifications.html) provide a
paid inbox with configurable notification actions and broadcast delivery.
[Filament](https://github.com/filamentphp/filament) (MIT) supports persisted
notifications with polling or WebSockets. [Noticed](https://github.com/excid3/noticed)
(MIT) models per-recipient delivery in Rails and supports several channels.
ActiveAdmin follows Filament's database and polling approach and uses one stored
notice per recipient. It reuses the existing host context and data permissions
for linked records. WebSocket delivery and external channels are outside v1.

## Media library decision

ActiveAdmin ships an opt-in [media library](media-library.md) as a resource with
one stored file per asset. The regular resource pages provide search, preview,
download, replacement, and deletion under the host's resource permissions,
rows, and field rules. Other records can reference the same asset through a
relation. A global inventory of existing attachments and rich-text insertion
are outside this scope.

[Avo's paid media library](https://docs.avohq.io/4.0/media-library.html)
indexes attachments and supports insertion in rich text. [Spatie Media Library](https://github.com/spatie/laravel-medialibrary)
(MIT) associates files with Eloquent models and builds image variants.
[Payload](https://github.com/payloadcms/payload) (MIT) exposes uploads as a
collection that other records can reference. ActiveAdmin uses a dedicated asset
resource with a file field so access, transformations and storage cleanup
share the existing resource implementation.

## Shared-table record types decision

[Avo](https://docs.avohq.io/4.0/guides/single-table-inheritance.html) (LGPLv3
core) resolves record links from Rails STI model classes.
[Active Record](https://github.com/rails/rails/blob/main/activerecord/lib/active_record/inheritance.rb)
(MIT) maps stored type names to Ruby classes.
[SQLAlchemy](https://github.com/sqlalchemy/sqlalchemy/blob/main/doc/build/orm/inheritance.rst)
(MIT) uses an explicit discriminator and per-class identities. ActiveAdmin
uses the explicit discriminator on separate resource declarations over
the existing SeaORM entity. This keeps one Rust record model and allows
each subtype page to declare its own fields and rules without an ORM-level
class hierarchy. A link only switches to a subtype visible to the viewer.

## List loading decision

[Avo](https://docs.avohq.io/4.0/performance.html) (LGPLv3 core) combines
eager loading with a rendered-row cache that can outlive a request.
[SeaORM's loader](https://github.com/SeaQL/sea-orm/blob/master/src/query/loader.rs)
(MIT or Apache-2.0) and [SQLAlchemy's select-in loader](https://github.com/sqlalchemy/sqlalchemy/blob/main/doc/build/orm/queryguide/relationships.rst)
(MIT) fetch related rows separately from the page query, grouping them by
key. ActiveAdmin applies the same strategy using its existing resource
permissions and repository layer. A page-local cache shares target rows
across fields while every new request still sees current permissions and
association labels.

## Request context decision

[Avo](https://docs.avohq.io/4.0/avo-current.html) (LGPLv3 core) exposes its
viewer and app context through request-local Ruby state.
[Tokio task locals](https://github.com/tokio-rs/tokio/blob/master/tokio/src/task/task_local.rs)
(MIT) scope values to a future and require explicit propagation to spawned
tasks. [Axum extensions](https://github.com/tokio-rs/axum/blob/main/axum/src/extension.rs)
(MIT) hold values on one HTTP request. ActiveAdmin uses an Axum request
extension to pass the result into the existing `Context`. Callbacks and queued
actions can then share it through ordinary context clones.

## Record sections decision

[Avo](https://docs.avohq.io/4.0/fields-layout-api.html#tab) (LGPLv3 core)
loads deferred tabs on Show and keeps Edit ready for full form validation.
[React-admin](https://github.com/marmelab/react-admin) (MIT) routes tabs
through individual paths. [Filament](https://github.com/filamentphp/filament/blob/5.x/packages/schemas/src/Components/Tabs.php)
(MIT) supports restoring the selected tab from a query parameter. ActiveAdmin
extends its existing field layout and fragment navigation, so switching
tabs keeps the form and its dirty state mounted. Deferred tabs use the
record reader and its permissions to fetch just the fields in one tab.

## Resource color and shortcut decision

[Avo](https://docs.avohq.io/4.0/resources-api.html#navigation) uses resource
defaults for sidebar shortcuts and delegates key sequences to
[`@github/hotkey`](https://github.com/github/hotkey) (MIT). Avo's core uses
[LGPLv3](https://github.com/avo-hq/avo/blob/main/LICENSE.md), with commercial
terms for its paid editions.
[React-admin](https://github.com/marmelab/react-admin) (MIT) lets hosts
configure shortcuts on [individual menu items](https://marmelab.com/react-admin/Menu.html).
ActiveAdmin adds resource defaults to its existing menu resolver and sequence
handler. This keeps visibility rules and shortcut conflict checks in the
same place and avoids another browser dependency. A six-digit accent works
with the app's palette while keeping heading text in the panel's usual color.

## Direct upload decision

[Avo](https://docs.avohq.io/4.0/fields/file.html#upload-large-files-directly-to-storage)
uses Rails [Active Storage](https://github.com/rails/rails/tree/main/activestorage)
(MIT). Active Storage creates a database blob before the browser uploads and
returns a signed identifier to attach to a record.
[Uppy](https://github.com/transloadit/uppy) (MIT) provides an S3 upload client
with optional multipart uploads and requires host endpoints to sign them.
ActiveAdmin uses a single PUT via the existing file input and Loco storage
adapter. This keeps existing string and JSON file columns, preserves the
provider abstraction, and avoids an upload client dependency or a new blob
table. Verification binds the resulting key to the form's permissions and
record scope. Multipart and resumable transfers are outside this scope.

## Kanban decision

ActiveAdmin ships an opt-in [Kanban board](lists.md#kanban-board) for one
resource at a time. Columns follow a static select or status field. The
board groups the current list page, renders cards from visible fields, and
moves records through the panel writer. Native drag and drop uses the same
interaction pattern as row ordering. The move selector supports keyboard
and touch. Card order follows the list sort.

[Avo's paid Kanban add-on](https://docs.avohq.io/4.0/kanban-boards.html)
supports independent boards and applies resource rules to card moves.
[dnd-kit](https://github.com/clauderic/dnd-kit) (MIT) offers sortable
collections and input sensors. [Pragmatic Drag and Drop](https://github.com/atlassian/pragmatic-drag-and-drop)
(Apache-2.0) provides low-level adapters for native drag operations.
ActiveAdmin reuses its existing drag pattern and select controls for
between-column moves. Persistent card order and cross-resource boards
are outside this scope.

## Calendar decision

ActiveAdmin ships an opt-in, read-only [calendar view](lists.md#calendar-view)
on database-backed resource indexes. It covers month and week, timed and
all-day spans, list filters, row colors, and links to records. The panel
queries only the requested date range and uses the same authorization, row
rules, and field visibility as the resource list.

[Avo's paid Calendar add-on](https://docs.avohq.io/4.0/calendar-view.html)
queries the active date range and also offers previews and calendars on
association panels. [FullCalendar](https://github.com/fullcalendar/fullcalendar)
provides MIT-licensed month and time-grid plugins with a React adapter,
built-in locale data, and static CSS compatible with the panel's CSP.
[React Big Calendar](https://github.com/bigcalendar/react-big-calendar) is
also MIT-licensed and integrates directly with React. It pairs the calendar
with a separate date localizer. ActiveAdmin uses FullCalendar's standard plugins
to reuse the month and week layouts. Its React adapter uses the Temporal
polyfill and the layouts require no scheduler license. Drag editing, previews, association calendars, and
external calendar sync are outside this scope.

## Standalone forms and pages decision

ActiveAdmin ships [standalone page forms](forms.md#standalone-page-forms).
A page can present scalar inputs, prefill declared visible fields from a
readable resource record, and call a Rust handler with validated input.
One level of subnavigation organizes related pages. Pages may also render a
custom script through the existing page API.

[Avo's paid Forms & Pages add-on](https://docs.avohq.io/4.0/forms-and-pages.html)
uses reusable form classes and a page hierarchy. [Filament](https://github.com/filamentphp/filament)
(MIT) embeds form schemas in Laravel Livewire and lets the component own
submission and state. [Django admin](https://github.com/django/django/blob/main/django/contrib/admin/sites.py)
(BSD-3-Clause) wraps custom views with an admin permission and leaves the
form and template to the host. ActiveAdmin uses its existing page authorization,
resource lookup, React field widgets and Rust validation. The handler owns
host operations. The initial scope covers one native form per page and
leaves uploads, relationship inputs and multiple forms on a page outside
the declaration API.

## Record collaboration decision

ActiveAdmin ships opt-in [comments and a record timeline](records.md#record-comments-and-timeline).
The same timeline shows recent history when the panel has history enabled.
Readers must be able to reach the record. A separate rule grants posting
and removing one's own comments. Comments have their own storage and
tenant scope. Existing history continues to record panel and app changes.

[Avo's paid Collaboration add-on](https://docs.avohq.io/4.0/collaboration.html)
combines comments, emoji reactions and watched field changes.
[Odoo Chatter](https://github.com/odoo/odoo/blob/19.0/addons/mail/models/mail_thread.py)
(LGPL-3.0) uses a message-thread mixin for posts, tracking and follower
notifications. [PaperTrail](https://github.com/paper-trail-gem/paper_trail)
(MIT) tracks model changes in an audit store and leaves conversation to
the host. ActiveAdmin follows the separate-storage approach for audit events
and comments, then combines them on the detail page. Reactions, mentions,
notifications and subscriptions are outside the initial scope.

## CSV import decision

ActiveAdmin ships opt-in [CSV import](lists.md#import-records-from-csv) on
resource lists. Users map columns, review sample data and validation errors,
then confirm creation. The confirmation is single use and tied to the previewed
file, mapping, user, resource and tenant.

[Avo's assistant](https://docs.avohq.io/4.0/ai-what-you-can-ask.html) proposes
a mapping and asks for confirmation before creating rows.
[Filament](https://github.com/filamentphp/filament) (MIT) uses declarative
import columns and queues imports with per-row failure reports.
[django-import-export](https://github.com/django-import-export/django-import-export)
(BSD-2-Clause) supports a dry-run confirmation workflow and optional whole-job
transactions. ActiveAdmin uses
[rust-csv](https://github.com/BurntSushi/rust-csv) (MIT or Unlicense) for file
parsing and the existing record writer for saves. The initial scope uses a
bounded synchronous import with per-row outcomes. Upsert and templates are
tracked in
[issue #237](https://github.com/TOMOSIA-VIETNAM/activeadmin/issues/237).

## Security overview decision

[Avo](https://github.com/avo-hq/avo) (LGPL-3.0) documents its Rails admin
security controls and published fixes in one
[security overview](https://docs.avohq.io/4.0/security.html).
[Django](https://github.com/django/django/blob/main/LICENSE) (BSD-3-Clause) uses
a [deployment checklist](https://docs.djangoproject.com/en/stable/howto/deployment/checklist/)
and `check --deploy` to inspect settings the framework owns. ActiveAdmin adds
checks for its builders to the [existing protected status page](customization.md#configuration-status).
The host app or proxy can control HTTPS, sessions and storage overrides, so
operators verify those settings against the production checklist. The
[security policy](../SECURITY.md) uses GitHub advisories for published fixes.

## Related creation dialog decision

[Avo core](https://github.com/avo-hq/avo/blob/main/LICENSE.md) (LGPL-3.0)
reuses the Rails resource form and its
[slots](https://docs.avohq.io/4.0/slots.html#support-creation-modals-and-repeated-controls)
inside a belongs-to creation modal.
[Filament](https://github.com/filamentphp/filament/blob/4.x/LICENSE.md) (MIT)
uses an [action with its own schema and relationship-aware persistence](https://github.com/filamentphp/filament/blob/4.x/packages/actions/src/CreateAction.php).
ActiveAdmin reuses its record form and regular save operation in both dialogs.
The belongs-to field verifies the new record is an eligible choice. The
has-many list reloads with its current filters and order.

## Where ActiveAdmin differs

Everything above that Avo sells separately (authorization, scopes, search) would
be part of the library. Declarations are checked when the app boots.

## Sources

- <https://docs.avohq.io/4.0/> (fields, field options, associations, actions,
  authorization, resources, controllers, search, filters, multitenancy,
  custom tools)
- <https://avohq.io/pricing>
