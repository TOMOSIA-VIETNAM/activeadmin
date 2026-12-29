# Upgrading

What to change in your app when moving to a newer minor version. Newest first;
if you skip versions, apply each section in turn, oldest first.

## From 0.2 to 0.3

The panel is split in several crates. Your app still depends on `activeadmin`
only, and the names you import from it stay the same.

```toml
activeadmin = "0.3"
```

### Mounting needs the `Mount` trait

`mount`, `mount_with`, `routes` and `connect_webhooks` are methods of a trait.
Bring it into scope wherever you call one:

```rust
use activeadmin::Mount;
```

### `Context` instead of `AppContext`

| Before | Now |
| --- | --- |
| `Context::from(&app_context)` | `activeadmin::context_of(&app_context)` |
| `Tenant::new(key, label, app_context)` | `Tenant::new(key, label, activeadmin::context_of(&app_context))` |
| `delete_unused_uploads(app_context, age)` | `delete_unused_uploads(activeadmin::context_of(app_context), age)` |

### Errors in a Loco function

`?` no longer turns a panel `Error` into a Loco error. Convert it:

```rust
.map_err(activeadmin::loco_error)?
```

## From 0.1 to 0.2

Set the version, build, and follow the compiler. Then go through this page: the
first section is about what the compiler can't tell you.

```toml
activeadmin = "0.2"
```

Coming from 0.1.0, also read "Before you upgrade" under 0.1.1 in the
[changelog](../CHANGELOG.md). It covers edit locks, webhooks, impersonation and
rules declared twice.

### Resources without a rule are closed

A resource with neither `.authorize(..)` nor `.policy(..)` used to be open to
everyone let into the panel. Now nobody can use it, and it isn't in the menu.
`mount` logs the names of the ones it closes.

Give each a rule:

```rust
posts::resource().authorize(|ctx, pid, action| async move {
    action == Action::Read || is_editor(&ctx, &pid).await
})
```

Or keep things as they were, for the whole panel:

```rust
ActiveAdmin::new("App").open_by_default()
```

Remove `.explicit_authorization()`: it does nothing now. Panels with
[roles](permissions.md#roles-in-the-database) need no change.

### The old names are gone

Search the app, its scripts and its environment for `station`:

| Before | Now |
| --- | --- |
| `Station` | `ActiveAdmin` |
| `CardDensity` | `Density` |
| `window.station`, `station.page(...)`, `station.field(...)` in scripts | `window.activeadmin`, `activeadmin.page(...)`, `activeadmin.field(...)` |
| `X-Station-Request` | `X-ActiveAdmin-Request` |
| `STATION_URL`, `STATION_API_TOKEN`, `STATION_MFA_TOKEN`, `STATION_LOCALE`, `STATION_PATH` | `ACTIVEADMIN_...` |
| MCP tools `station_...` | `activeadmin_...` |

The compiler finds only the first two. A script that still says `station.` fails
in the browser, and a request that signs in with a cookie and sends the old header
is refused.

These stay as they are, so there is nothing to move: the folders of uploaded files,
the `loco_rs::station` log target and the name of your own builder function. What
the browser keeps moves to the new names by itself.

### `match` needs a `_` arm

`Kind`, `Error`, `SourcePredicate` and `AssistantContext` may get more variants
without a breaking release:

```rust
.field_defaults(|kind, field| match kind {
    Kind::Datetime => field.sortable(),
    _ => field,
})
```

In a source of your own, answer a `SourcePredicate` you don't know with no rows or
an error. Leaving it out would show rows the filter should hide.

`SourceQuery`, `DashboardCardContext`, `FieldActionContext`, `ActionParent`,
`ActionFile`, `AssistantRequest` and `AssistantMessage` are made by the panel, and
can't be written as struct literals. In a test, start from
`SourceQuery::default()` and set what you need.

### The parts of a `Field` are private

Use the builder methods rather than setting `field.label` and the like. To look at a
field, there are `field.key()` and `field.kind()`.

### Fields added twice

`mount` refuses a field added twice to the list, the record page or the form. Once
for the list and once for the form is fine.

### Files of other records

A save that puts a file in a record is refused with 422 when only records the user
can't reach hold that file. The panel's own form always uploads, so this is about
scripts that copy a path from one record to another: they need to run as someone
who can read both.
