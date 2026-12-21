# station compared with Avo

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
| Primary keys | An `id` column, integer or UUID | Any, including slugs |
| Custom pages | None | Custom tools |
| Display formatting | Only by writing a JavaScript component | `format_using` in Ruby |

## Gaps in convenience

- Search across all resources at once (paid in Avo)
- Warn before leaving a form with unsaved changes
- Dark mode

## Left out on purpose

Kanban, calendar and map views, notifications, comments, AI chat and MCP. They
are products of their own rather than part of administering records.

## REST API decision

Station ships an opt-in [REST API v1](rest-api.md) with resource CRUD,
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
compile-time OpenAPI declarations. Station builds the document at
request time because grants and field visibility depend on the caller.

### Command-line client

Station ships a [record CLI](rest-api.md#command-line-client) in the existing
`cargo station` binary. It provides CRUD, single-page listing and OpenAPI
export as JSON using the same bearer credentials and REST policy checks.
The host continues to manage credentials and configure REST resources.

[Avo's client](https://docs.avohq.io/4.0/cli.html) bundles resource discovery,
table output and local login with its CLI add-on. [GitHub CLI](https://github.com/cli/cli)
(MIT) accepts JSON files and stdin and exposes raw API output for scripts.
[HTTPie CLI](https://github.com/httpie/cli) (BSD-3-Clause) offers general-purpose
HTTP commands, formatting and persistent sessions. Station uses typed record
commands with JSON input and output for scripting. Its transport
uses [Reqwest](https://github.com/seanmonstar/reqwest) (MIT or Apache-2.0).

## Where station differs

Everything above that Avo sells separately (authorization, scopes, search) would
be part of the library. Declarations are checked when the app boots.

## Sources

- <https://docs.avohq.io/4.0/> (fields, field options, associations, actions,
  authorization, resources, controllers, search, filters, multitenancy,
  custom tools)
- <https://avohq.io/pricing>
