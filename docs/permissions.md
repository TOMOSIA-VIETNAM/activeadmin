# Permissions

`ActiveAdmin::authorize` decides who gets into the panel. To limit what they can
do with one resource, give it a rule:

```rust
use activeadmin::Action;

// Everyone may look, only owners may change things.
products::resource().authorize(|ctx, user_pid, action| async move {
    action == Action::Read || is_owner(&ctx, &user_pid).await
})
```

The actions are `Read`, `Create`, `Update` and `Delete`. A resource without a
rule [allows none of them](#a-rule-for-every-resource). Without `Read`, a resource is invisible: it leaves the
menu, other resources stop showing its names, and writing to it is refused too.

To keep all the rules of a resource in one type, use a
[`Policy`](parts.md#permissions-as-a-type).

### Per record

When the answer depends on what the record holds, look at it:

```rust
orders::resource().authorize_record(|_ctx, _user_pid, action, order| async move {
    // Paid orders stay.
    action != Action::Delete || order["status"] != "paid"
})
```

It's asked before a record is edited (`Update`) or deleted (`Delete`), and
before a custom action runs on it (with what the action requires). The resource
rule above must allow it too.

The record stays visible; its buttons that wouldn't work are left out, and the
API refuses with status 403. An action run on many records skips the ones it may
not touch and says how many. To hide records altogether, use `rows`, below.

Lists ask about every row they show, so keep the rule quick.

## A rule for every resource

A resource without `.authorize` or a [`Policy`](parts.md#permissions-as-a-type)
is closed: it is left out of the menu, search and every page, and its API answers
403. So a forgotten rule shows nothing to anyone, and `mount` logs which
resources have none.

```rust
ActiveAdmin::new("App")
    .authorize(is_admin)
    .resource(posts::resource().authorize(editors))
    .resource(invoices::resource()) // no rule: nobody can use it
```

For a resource that really is for everyone let into the panel, say so:
`.authorize(|_, _, _| async { true })`. `cargo activeadmin resource` writes that
line into each resource it generates: narrow it as needed. When everyone in the
panel may do everything, say it once instead:

```rust
ActiveAdmin::new("App")
    .open_by_default() // resources without a rule are open
    .authorize(is_admin)
```

`rows` and `authorize_record` don't count as the rule: they narrow which records,
and say nothing about who may use the resource. With [roles](#roles-in-the-database)
no rule is needed: once the first superadmin is named, the roles decide, and what
none allows is refused.

The [configuration status page](customization.md#configuration-status) warns about
resources without a rule, whether they are open or closed.

## Multiple tenants

Enable a tenant switcher with `ActiveAdmin::tenants`. Register each tenant with
a stable key, a display label, and its Loco app context. Give each context its
own database or schema, plus a dedicated storage namespace and appropriately
scoped services for any app callbacks that use them.

```rust,ignore
use activeadmin::{context_of, ActiveAdmin, Mount, Rows, Tenant};

let panel = ActiveAdmin::new("Shops")
    .authorize(may_use_admin)
    .tenants(
        [
            Tenant::new("north", "North shop", context_of(&north_app)),
            Tenant::new("south", "South shop", context_of(&south_app)),
        ],
        |identity_app, pid| async move {
            account_keys_for(&identity_app.db, &pid).await
        },
    )
    .resource(orders::resource().tenant_rows(|app, pid, tenant| async move {
        let scope: Rows = visible_orders(&app.db, &tenant, &pid).await;
        scope
    }));
panel.mount(router, &identity_app)?;
```

Run the resources' migrations and any enabled ActiveAdmin migrations for
history, versions, locks, saved views and roles in each tenant database.
Sign-in, the membership lookup and two-step sign-in use the identity context
passed to `mount`. The tenant discovery route lists only the registered keys
the signed-in user can use. Return an empty list if membership cannot be
verified.

The selection is remembered in the browser tab. Every data request uses
`/admin/api/tenants/<key>/…`, including list queries, edits, search, dashboards,
actions and downloads. The server rechecks membership on every request.
The selected database, storage and background-job state follow that route.
App callbacks that receive a `Context` get the tenant's context. Existing
`rows` rules keep working there. Use `tenant_rows` instead when a rule also
needs the resolved key.

Keys must be unique and use letters, digits, `-` or `_`. Mount rejects empty
catalogs, invalid keys or labels, and `tenant_rows` without a tenant catalog.
Custom repositories have a single app-defined backend and require a
single-tenant panel. Public rich-text pictures keep their public-by-address
behavior and include the tenant key in the URL. For private media use file
fields. `delete_unused_uploads` checks each tenant's database and storage.

## Rows per user

Permissions say what someone may do with a resource. `rows` says **which
records**: one shop's orders, or an author's own posts.

```rust
use sea_orm::{ColumnTrait, Condition};
use activeadmin::Rows;

orders::resource().rows(|ctx, user_pid| async move {
    match shop_of(&ctx, &user_pid).await {
        Some(shop) => Condition::all().add(orders::Column::ShopId.eq(shop)).into(),
        None => Rows::None,
    }
})
```

Return a condition, `Rows::All` or `Rows::None`. Rows outside it don't exist as
far as that user can tell:

- They're left out of lists, search, exports, dropdowns and `has_many` lists,
  and opening, editing, deleting or acting on one answers "not found".
- A record can't be created or edited so that it ends up outside.
- A record that already points at one keeps doing so when saved, without its
  name being shown.

Your own queries aren't limited: dashboard cards, and whatever a custom action
looks up besides the records it was given. Nor are
[pictures](files-and-rich-text.md#pictures) in rich text, which anyone with the address can see.

## Fields per user

Hide a field from some users, or let them see it without changing it:

```rust
use activeadmin::{Context, Field};

async fn manager(ctx: Context, user_pid: String) -> bool {
    is_manager(&ctx, &user_pid).await
}

// only managers know the cost
Field::number("cost").visible_if(manager)
// everyone sees the price, only managers change it
Field::number("price").editable_if(manager)
```

To anyone else a hidden field doesn't exist: it's left off every page, export
and history entry, can't be searched, sorted or filtered by, and is ignored if
sent. A field they may not edit is like a `readonly` one.

When such a user creates a record, a column that can't be empty needs a default
from the database or from [`before_save`](records.md#hooks).

## Associations

A `has_many` or `has_one` follows the child resource's permissions.
[`.authorize_association`](relations.md#association-permissions) can narrow
that one association: view, create, attach, detach, and destroy. It never
grants something the child resource already refuses. A denied view is treated
as if the association were not declared. Create and destroy here cover the
association panel and nested rows; the child resource's own New and Delete
pages stay on the child's permissions.

## Roles in the database

To give people roles without changing code, keep them in a table:

```rust
ActiveAdmin::new("App")
    .roles::<admin_roles::Entity, admin_roles::ActiveModel>()
```

The table needs, besides `id`: `name` (text), `superadmin` (boolean),
`permissions` (JSON) and `members` (JSON). A migration:

```rust
.col(string(Roles::Name))
.col(boolean(Roles::Superadmin).default(false))
.col(json(Roles::Permissions))
.col(json(Roles::Members))
```

Superadmins get a **Roles** page in the menu: a matrix of every resource and
the four actions, with the fields of each to hide or make read-only, and the
`pid`s of who is in the role. Everything is listed from your resources, so a
new one shows up at once.

- A user may have several roles; what they allow adds up. A user in none may do
  nothing. A superadmin may do everything and set the roles.
- It comes **on top of** the rest: `ActiveAdmin::authorize` still decides who
  gets in, and a resource's `authorize` rule and a field's `visible_if` and
  `editable_if` must also say yes. [`rows`](#rows-per-user) still limits which
  records.
- Allowing anything allows reading; a hidden field is gone as described under
  [fields per user](#fields-per-user).
- Until a superadmin role has a member, every user let in is a superadmin, so
  the first one can be named. Do that first: the page says so.
- The last superadmin role with someone in it can't be deleted, emptied or
  turned into an ordinary one.
- Roles are read from the table and kept for 30 seconds; a change made through
  the page counts at once on that server, and on others within 30 seconds. If
  the table can't be read (or holds more than 1000 roles), no one gets any
  rights from it, superadmins included, and the roles page answers with an
  error; the next request reads the table again.
- Changes to a role go to the [history](records.md) (kept by role, so it is not
  shown anywhere yet).
- `mount` refuses a table without the columns.
- Roles don't limit custom pages, dashboard cards or what your own code does.

## What a user sees

A record that doesn't exist, or that's outside `rows`, shows a "not found" page,
and so does a resource the user may not read, so neither gives away what's
there. Opening a form without the permission to save it says so at once. The
server checks every request whatever the pages show.

## Two-step sign-in

Besides the password, ask for a code from an authenticator app (any TOTP app:
Google Authenticator, 1Password, Authy…):

```rust
ActiveAdmin::new("App")
    .mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>()
    .require_mfa() // optional: everyone must have it
```

The table is yours, like the [history](records.md)'s. It needs these columns
besides `id`:

| column | type |
|---|---|
| `pid` | text, unique |
| `secret` | text |
| `enabled` | boolean |
| `recovery_codes` | JSON |
| `last_step` | integer, may be empty |

`mount` refuses a table without them, and `require_mfa` without `mfa`.

- A user turns it on from the menu at the foot of the sidebar: the panel shows
  a QR code (and the key, to type by hand), asks for the code the app shows,
  and then gives ten recovery codes, once.
- From then on each sign-in asks for a code (or a recovery code) after the
  password. The proof is good for 12 hours of that sign-in, is checked on every
  request, and is tied to the user and the sign-in token: signing in again asks
  again. It is signed with the app's JWT secret, so rotating the secret ends
  every proof.
- A code works once; the recovery codes are kept only as hashes and each works
  once. Five wrong codes in a row lock the user out for five minutes (counted
  in the server's memory, so per server, and cleared by a restart).
- With `require_mfa`, a user who hasn't set it up is taken to that first, and
  nothing else of the panel works until they have; it can't be turned off.
- The panel only guards itself: your app's own `/api/auth/login` still gives a
  token to those who know the password, and the app's other routes don't ask
  for the code.
- Turning it off, for a user who is allowed to, is `POST /admin/api/mfa/disable`
  with a code. A user who has lost both their app and their recovery codes needs
  the app's developer to delete or reset their row in the table.
- These steps are not written to the history.

## Signing in as someone else

Let an admin act as another user, then go back:

```rust
users::resource()
    .field(Field::text("pid"))
    .field(Field::text("name"))
    .impersonate(|_ctx, _admin_pid, _target| async { true })
```

The resource needs a text field `pid`, the same identifier sign-in uses. The
column may be text or a UUID, as Loco's users table is. The callback is asked
whether this admin may impersonate this record.

- The record page has **Impersonate**. A banner says who you are signed in as,
  with **Stop** to return.
- The temporary token lasts an hour. It is signed with the app's JWT secret, or
  with `ActiveAdmin::signing_key` on an app that isn't a Loco app.
- It works only in the tenant it began in. **Stop** ends it at once, and so does
  losing the right to start it: that is asked again on every request. A stopped
  token is remembered by the server process that stopped it, so with several
  processes another one may accept it until its hour is over.
- While it lasts, you can't set up, give or turn off that user's second step.
- While it lasts, the panel treats you as that user: `authorize`, `rows`,
  fields and later history entries use their `pid`. Getting into the panel
  still depends on the original admin.
- By default you can't impersonate yourself, or anyone who can already enter
  the panel. You also can't start a second impersonation while one is running.
- A record outside `rows` is not found. The callback returning `false` is
  refused.
- If history is on, starting and stopping are written on the user's record.
- `mount` refuses a missing `pid` field, a singleton, or a missing signing key.

The REST API does not accept an impersonation token.

## Hidden record ids

Sequential ids can be written as sqids, so a URL doesn't count the rows:

```rust
use activeadmin::{ActiveAdmin, Sqids};

ActiveAdmin::new("App").obfuscate_ids(Sqids::default())
```

- Every panel URL and JSON id of an integer record is the encoded form, including foreign keys, filters, history and search.
- A bare number, or any other bad id, is not found.
- UUID, string and [composite](getting-started.md#composite-keys) ids stay as they are.
- `authorize`, `rows` and history still decide what a person may see. An encoded id of a record outside `rows` is not found.
- `mount` refuses an alphabet that is too short, repeats a character, or uses anything besides letters, digits, `-` and `_`.

