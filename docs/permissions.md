# Permissions

Control who gets into the panel and what they can do. `ActiveAdmin::authorize`
decides who gets in. Each resource then needs its own rule:

```rust
use activeadmin::Action;

// Everyone may look, only owners may change things.
products::resource().authorize(|ctx, user_pid, action| async move {
    action == Action::Read || is_owner(&ctx, &user_pid).await
})
```

The actions are `Read`, `Create`, `Update` and `Delete`. A resource without a rule
[allows none of them](#a-rule-for-every-resource). Without `Read`, a resource is
invisible: it leaves the menu, other resources stop showing its names, and writing
to it is refused.

To keep a resource's rules in one type, use a
[`Policy`](parts.md#permissions-as-a-type).

### Per record

Let the answer depend on the record:

```rust
orders::resource().authorize_record(|_ctx, _user_pid, action, order| async move {
    // Paid orders stay.
    action != Action::Delete || order["status"] != "paid"
})
```

It is asked before a record is edited (`Update`), deleted (`Delete`) or acted on by
a custom action (with what the action requires). The resource rule must allow it
too.

The record stays visible, without the buttons that wouldn't work, and the API
answers 403. An action on many records skips those it may not touch and says how
many. Lists ask about every row they show, so keep it quick. To hide records
altogether, use [`rows`](#rows-per-user).

## A rule for every resource

A resource without `.authorize` or a [`Policy`](parts.md#permissions-as-a-type) is
closed: left out of the menu, search and every page, and its API answers 403. So a
forgotten rule shows nothing to anyone, and `mount` logs which resources have none.

```rust
ActiveAdmin::new("App")
    .authorize(is_admin)
    .resource(posts::resource().authorize(editors))
    .resource(invoices::resource()) // no rule: nobody can use it
```

For a resource everyone in the panel may use, say so:
`.authorize(|_, _, _| async { true })`. `cargo activeadmin resource` writes that line
into each generated resource; narrow it as needed. When everyone may do everything,
say it once:

```rust
ActiveAdmin::new("App")
    .open_by_default() // resources without a rule are open
    .authorize(is_admin)
```

`rows` and `authorize_record` don't count as the rule: they narrow which records,
not who may use the resource. With [roles](#roles-in-the-database) no rule is
needed: once the first superadmin is named, roles decide, and what none allows is
refused.

The [configuration status page](customization.md#configuration-status) warns about
resources without a rule, open or closed.

## Multiple tenants

Give each shop or client its own data, with a tenant switcher:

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

Each tenant has a stable key, a label and its Loco app context.

**Set up**

- Give each context its own database or schema, a dedicated storage namespace and
  suitably scoped services for callbacks that use them.
- Run your resources' migrations, and ActiveAdmin's for history, versions, locks,
  saved views and roles, in each tenant database.
- Return an empty list from the membership lookup if it can't be verified.

**How it works**

- Sign-in, membership lookup and two-step sign-in use the identity context passed to
  `mount`.
- The switcher lists only the tenants the user may use. The choice is kept in the
  browser tab.
- Every data request goes to `/admin/api/tenants/<key>/…` (lists, edits, search,
  dashboards, actions, downloads), and membership is rechecked each time.
- Callbacks receiving a `Context` get the tenant's. Existing `rows` rules keep
  working; use `tenant_rows` when a rule needs the key.

**Limits**

- Keys are unique letters, digits, `-` or `_`. `mount` rejects empty catalogs,
  invalid keys or labels, and `tenant_rows` without tenants.
- Custom repositories have one app-defined backend and need a single-tenant panel.
- Public rich-text pictures stay public by address, with the tenant key in the URL.
  Use file fields for private media.
- `delete_unused_uploads` checks each tenant's database and storage.

## Rows per user

Permissions say what someone may do with a resource. `rows` says **which records**,
such as one shop's orders or an author's posts:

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

Return a condition, `Rows::All` or `Rows::None`. Rows outside it don't exist for that
user:

- They're left out of lists, search, exports, dropdowns and `has_many` lists, and
  opening, editing, deleting or acting on one answers "not found".
- A record can't be created or edited so it ends up outside.
- A record already pointing at one keeps doing so when saved, without showing its
  name.

Your own queries aren't limited: dashboard cards, and whatever a custom action looks
up beyond the records it was given. Nor are
[pictures](files-and-rich-text.md#pictures) in rich text, which anyone with the
address can see.

## Fields per user

Hide a field from some users, or let them see it but not change it:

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

To others a hidden field doesn't exist: it's off every page, export and history
entry, can't be searched, sorted or filtered, and is ignored if sent. A field they
may not edit behaves like `readonly`.

When such a user creates a record, a column that can't be empty needs a default from
the database or [`before_save`](records.md#hooks).

## Associations

A `has_many` or `has_one` follows the child resource's permissions.
[`.authorize_association`](relations.md#association-permissions) can narrow one
association: view, create, attach, detach and destroy. It never grants what the child
refuses. A denied view is as if the association weren't declared. Create and destroy
here cover the association panel and nested rows; the child's own New and Delete
follow the child's permissions.

## Roles in the database

Give people roles without changing code:

```rust
ActiveAdmin::new("App")
    .roles::<admin_roles::Entity, admin_roles::ActiveModel>()
```

Besides `id`, the table needs `name` (text), `superadmin` (boolean), `permissions`
(JSON) and `members` (JSON). A migration:

```rust
.col(string(Roles::Name))
.col(boolean(Roles::Superadmin).default(false))
.col(json(Roles::Permissions))
.col(json(Roles::Members))
```

Superadmins get a **Roles** page: a matrix of every resource and the four actions,
the fields of each to hide or make read-only, and the `pid`s in the role. It is built
from your resources, so new ones show up at once.

**Set up a superadmin first.** Until a superadmin role has a member, every user let
in is a superadmin, so you can name the first one. The page says so.

**How roles combine**

- A user's roles add up. A user in none may do nothing. A superadmin may do
  everything and set roles.
- Roles come **on top of** the rest: `ActiveAdmin::authorize` still decides who gets
  in, and `authorize`, `visible_if` and `editable_if` must also agree.
  [`rows`](#rows-per-user) still limits records.
- Allowing anything allows reading. A hidden field is gone, as under
  [fields per user](#fields-per-user).
- The last superadmin role with a member can't be deleted, emptied or made ordinary.

**Behaviour**

- Roles are cached for 30 seconds. A change on the page applies at once on that
  server, within 30 seconds on others.
- If the table can't be read, or holds more than 1000 roles, nobody gets rights from
  it, superadmins included, and the roles page errors. The next request reads again.
- Role changes go to [history](records.md) by role, so they aren't shown anywhere
  yet.
- `mount` refuses a table without the columns.
- Roles don't limit custom pages, dashboard cards or your own code.

## What a user sees

A record that doesn't exist or is outside `rows`, and a resource you may not read,
show "not found", so neither gives away what's there. Opening a form without the
right to save says so at once. The server checks every request, whatever the pages
show.

## Two-step sign-in

Ask for a code from an authenticator app (any TOTP app: Google Authenticator,
1Password, Authy…) after the password:

```rust
ActiveAdmin::new("App")
    .mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>()
    .require_mfa() // optional: everyone must have it
```

The table is yours, like [history](records.md)'s, with these columns besides `id`:

| column | type |
|---|---|
| `pid` | text, unique |
| `secret` | text |
| `enabled` | boolean |
| `recovery_codes` | JSON |
| `last_step` | integer, may be empty |

`mount` refuses a table without them, and `require_mfa` without `mfa`.

**For the user**

- Turn it on from the menu at the foot of the sidebar: scan the QR code (or type the
  key), enter the app's code, and get ten recovery codes, shown once.
- Each sign-in then asks for a code or recovery code after the password.
- With `require_mfa`, users who haven't set it up are sent there first, nothing else
  works until then, and it can't be turned off.

**How it's protected**

- The proof lasts 12 hours, is checked on every request and is tied to the user and
  sign-in token, so signing in again asks again. It is signed with the app's JWT
  secret, so rotating it ends every proof.
- A code works once. Recovery codes are stored only as hashes, each usable once. Five
  wrong codes in a row lock the user out for five minutes (counted in memory, per
  server, cleared on restart).
- Only the panel is guarded: your app's `/api/auth/login` still gives a token for the
  password alone, and other routes don't ask for the code.

**Turning it off** is `POST /admin/api/mfa/disable` with a code, for users allowed to.
Someone who lost both the app and recovery codes needs a developer to delete or reset
their row. These steps aren't written to history.

## Signing in as someone else

Let an admin act as another user, then go back:

```rust
users::resource()
    .field(Field::text("pid"))
    .field(Field::text("name"))
    .impersonate(|_ctx, _admin_pid, _target| async { true })
```

The resource needs a text field `pid`, the identifier sign-in uses; the column may be
text or UUID, as Loco's users table is. The callback says whether this admin may
impersonate this record.

The record page gets **Impersonate**. A banner shows who you're signed in as, with
**Stop** to return.

**While it lasts**

- You are that user: `authorize`, `rows`, fields and new history entries use their
  `pid`. Getting into the panel still depends on the original admin.
- You can't set up, give or turn off their second step.

**Rules**

- By default you can't impersonate yourself or anyone who can already enter the panel,
  or start a second impersonation.
- A record outside `rows` is not found; the callback returning `false` is refused.
- The token lasts an hour, signed with the app's JWT secret, or
  `ActiveAdmin::signing_key` outside Loco. It works only in the tenant it began in.
- **Stop** ends it at once, as does losing the right, checked on every request. A
  stopped token is remembered by the process that stopped it, so with several processes
  another may accept it until the hour ends.
- With history on, start and stop are written on the user's record.
- `mount` refuses a missing `pid` field, a singleton or a missing signing key.

The REST API doesn't accept impersonation tokens.

## Hidden record ids

Stop URLs from counting your rows by encoding sequential ids as sqids:

```rust
use activeadmin::{ActiveAdmin, Sqids};

ActiveAdmin::new("App").obfuscate_ids(Sqids::default())
```

- Every panel URL and JSON id of an integer record is encoded, including foreign keys,
  filters, history and search.
- A bare number, or any other bad id, is not found.
- UUID, string and [composite](getting-started.md#composite-keys) ids stay as they are.
- `authorize`, `rows` and history still decide what a person sees. An encoded id
  outside `rows` is not found.
- `mount` refuses an alphabet that is too short, repeats a character or uses anything
  but letters, digits, `-` and `_`.
