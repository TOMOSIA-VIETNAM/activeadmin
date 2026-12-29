# Hooks, trash and history

What happens around a change: run your own code before and after it, let people
undo a delete, and keep a record of who changed what.

## Hooks

Run your code around saving and deleting. Every hook knows who is signed in.

```rust
use activeadmin::Resource;

posts::resource()
    // Before: fill in or change what gets written, or say why not.
    .before_save(|mut post| async move {
        let title = post.values.get("title").and_then(|t| t.as_str());
        if let (true, Some(slug)) = (post.is_new(), title.map(slugify)) {
            post.set("slug", slug);
        }
        post.set("updated_by", post.user_pid.clone());
        Ok(post)
    })
    // After: the record is saved, so an error here is only logged.
    .after_save(|post| async move {
        clear_cache(&post.ctx, &post.record["slug"]).await
    })
```

In `before_save`:

- `values` holds the columns about to be written, already checked against the form.
  A `PATCH` holds only those sent.
- `before` is the stored record, or `None` for a new one.
- `set` can write any column of the table, field or not.
- `Err("…")` saves nothing and shows the message on the form. To put it under a
  field, call [`refuse`](field-rules.md#rules-across-fields).

Deleting has its own pair:

```rust
orders::resource()
    .before_delete(|order| async move {
        if order.record["status"] == "paid" {
            return Err("A paid order can't be deleted".into());
        }
        Ok(())
    })
    .after_delete(|order| async move { clear_cache(&order.ctx, &order.record["id"]).await })
```

Hooks run when the panel creates, edits or deletes, not for custom actions. For
rules that must hold however a row is written, use SeaORM's `ActiveModelBehavior`.

## Inputs that aren't saved

Ask for something the table has no column for, such as "send a welcome email":

```rust
users::resource()
    .field(Field::boolean("send_welcome").virtual_input())
    .after_save(|user| async move {
        if user.inputs.get("send_welcome") == Some(&json!(true)) {
            send_welcome(&user.ctx, &user.record).await?;
        }
        Ok(())
    })
```

It is only on the create and edit forms, not the list, record page, exports or
history. `required`, `validate`, `default`, `help` and
[field permissions](permissions.md) work as usual.

`before_save`, `after_save` and `save_with` read what was typed from `inputs`, and
the resource's [`validate`](field-rules.md#rules-across-fields) sees it too. An edit
sends only what changed, so an unchecked box is absent. Ticking only that box writes
nothing and still runs the hooks.

A virtual password is passed as typed. It can't be compared with a stored one, which
is hashed by then.

## Saving and deleting your own way

A hook runs around the write. To replace the write, such as to go through a service
or cancel an order instead of removing it:

```rust
orders::resource()
    .save_with(|order| async move {
        match order.id() {
            Some(id) => amend(&order.ctx, id, order.values).await,
            None => place(&order.ctx, order.values).await,
        }
    })
    .destroy_with(|order| async move { cancel(&order.ctx, &order.record["id"]).await })
```

Forms, list edits, bulk edits and bulk deletes all go through them. Before they run,
the panel has checked permissions, `rows`, locked fields and the form, and run
`before_save` or `before_delete`. An `Err` is shown to the user.

**`save_with`** returns the id of the saved record. Write every value it gets,
`lock_version` included; the panel saves many-to-many choices. The panel can't keep
your write inside [`rows`](permissions.md): a record saved out of reach stays saved,
and the user is told.

**`destroy_with`** isn't run while other records point at the one being deleted, and
removing many-to-many links is its job. If the record is still there afterwards, it
is logged as an edit and `after_delete` doesn't run. With a [trash](#trash),
deleting still moves to trash, and `destroy_with` replaces deleting for good.

## Trash

Make deleting undoable with a nullable timestamp column:

```rust
products::resource().soft_delete("deleted_at")
```

Deleting then only sets the column. A **Trash** button on the list lets you restore
or delete forever, one or many at once.

Trashed records are left out of lists, search, exports, `has_many` lists and
dropdowns, and can't be edited or acted on. Records already pointing at one keep
doing so.

- Only deleting forever removes files, and is refused while other records use this
  one. Until then, a trashed record still counts for `unique`.
- Restoring needs `Update`, deleting forever needs `Delete`. Delete hooks run both
  times; in `before_delete` the column tells which.
- API: `GET ...?trashed=1` lists the trash, `POST .../{id}/restore` restores, and
  `DELETE .../{id}?forever=1` deletes for good.
- Your own queries, such as dashboard cards, still see everything.

## Undo a delete

Hold a delete back for a few seconds, with an **Undo** button:

```rust
products::resource().undoable_delete()        // 8 seconds
products::resource().undoable_delete_for(20)  // 1 to 60
```

Deleting from a list, a record page or in bulk sends nothing at once: rows are hidden
and not counted. **Undo** brings them back, with nothing sent. Otherwise the delete is
sent when time is up, also with a [trash](#trash). Deleting forever from trash isn't
held. Closing the tab, leaving the panel or leaving that page sends it.

The request is the ordinary one, so permissions, hooks, `destroy_with` and
[history](#history) apply as usual. A refusal reaches the user when the time is up.
The API doesn't wait. `mount` refuses less than 1 or more than 60 seconds.

## History

See who changed what, and when:

```sh
cargo activeadmin history   # with your database running
```

This creates an `admin_changes` table and adds it to your panel:

```rust
ActiveAdmin::new("My App")
    .history::<admin_changes::Entity, admin_changes::ActiveModel>()
    .user_name(user_name) // async fn(Context, user_pid: String) -> Option<String>
```

Each record page lists its last 50 events: created, edited (old and new values) or an
action run on it. A password is only noted as changed. Deleting a record keeps its
events, visible in the [audit log](#audit-log). Changes by your own code appear only
if you [record them](#changes-made-by-your-own-code).

`user_name` also names the signed-in user in the
[account menu](customization.md#account-profiles-and-staff-roles) when there is no
profile.

UUID and string ids need a string `subject_id` column. The command creates one; a
table from an earlier version has a number there, so change its type first.

### Undoing an edit

An edit in history has an **Undo** button for users who may edit the record. It puts
those fields back as a new edit, with the same permissions, validations and hooks,
logged as an undo.

It only works while those fields still hold what the edit left. If someone changed one
since, nothing is saved, so undo never takes a later edit with it. Other fields may
have changed.

There's no button on edits touching a password, file, rich text, location, or a field
you can't both see and edit. To restore a whole record, use [versions](#versions).

### Audit log

See everything that happened across resources, newest first, filtered by person,
resource, event and day:

```rust
ActiveAdmin::new("My App")
    .history::<admin_changes::Entity, admin_changes::ActiveModel>()
    .audit_log(|ctx, pid| async move { is_auditor(&ctx, &pid).await })
```

Without `audit_log` there is no page. Someone it allows sees only events of resources
they may read, rows they may reach and fields they may see. A deleted record has no
row to check, so its events show only to users whose `rows` is `Rows::All`, and never
on a resource with `authorize_record`.

### What deleted records held

A deletion is logged without the record's values. To keep them:

```rust
ActiveAdmin::new("My App")
    .history::<admin_changes::Entity, admin_changes::ActiveModel>()
    .keep_deleted_values()
```

Think first: deleting then no longer removes the data from your database. Passwords
are never kept. Trashed records are still there, so nothing extra is kept for them.

### Changes made by your own code

A job or endpoint of yours can add to the same history:

```rust
use activeadmin::Change;

Change::new("products", i64::from(product.id), "update") // the database table, the row
    .by("price-sync")                         // a user's pid, or the job's name
    .field("price", old_price, new_price)
    .record::<admin_changes::Entity, admin_changes::ActiveModel>(&ctx.db)
    .await?;
```

The action is `create`, `update` or `delete`. `.secret("column")` hides a column's
values.

With [autosave](forms.md#autosave), one editing session makes one entry, dated at its
first save. A field put back to its first value drops out, and the entry stays even if
empty. The panel keeps the session id under `_autosave` in the entry's `changes` (and a
version's `snapshot`); skip that key if you read the tables yourself.

## Versions

History says what changed. Versions let you see a record as it was, compare two and
go back:

```sh
cargo activeadmin versions   # with your database running
```

This creates an `admin_versions` table and adds it to your panel:

```rust
ActiveAdmin::new("My App")
    .versions::<admin_versions::Entity, admin_versions::ActiveModel>()
    .resource(posts::resource().versions(50))
```

By hand, the table needs `resource`, `record_id` and `user_pid` (text), `snapshot`
(JSON) and `created_at` (timestamp).

Every save through the panel or API keeps the form fields' values, up to your number,
dropping the oldest. A save that changes nothing adds none. A record saved before
versions were on gets its earlier state as a first version, by no one.

On the record page, **Versions** compares any two, or one with the current record.
**Go back to this version** saves it over the record, as a normal edit: same rules and
hooks, so one that wouldn't pass today is refused with why. History logs
`restore_version`, and the previous state stays as a version, so you can undo.

**What's left out**

- Only fields the form edits are kept. Files, passwords, computed and read-only fields
  (such as those [drafts](forms.md#drafts-and-publishing) keep) aren't, so going back
  doesn't touch them. A [repeater](repeaters-and-blocks.md#repeater) or
  [blocks](repeaters-and-blocks.md#blocks) with files is left out too, so no version points at a
  deleted file.
- Seeing versions needs `Read`, going back needs `Update`, on the record (`authorize`,
  `rows`). Fields you can't see are left out of comparisons and of what's written.
- Versions belong to the resource, so two resources on one table keep their own.
- A deleted record leaves its versions in the table, with no page to show them.

`mount` refuses `versions` without `ActiveAdmin::versions`, a number outside 1 to 500,
and a table without the columns.

## Deletion confirmation

Before permanently deleting, the panel says how many records point to the selection
through declared `belongs_to` or many-to-many fields. Each referring row counts once
per table, for records and fields you can read. Other restricted dependencies are
reported without counts or names. It also runs before **Delete forever** in the trash,
and links are checked again on confirm.

## Record comments and timeline

Let staff comment on records. Register your comment entity, then enable comments per
resource:

```rust
let panel = ActiveAdmin::new("Admin")
    .comments::<admin_comments::Entity, admin_comments::ActiveModel>()
    .resource(
        orders::resource().comments(|_, pid| async move { pid == "operator" }),
    );
```

The table needs an auto-incrementing integer primary key `id` and these non-null
columns:

| Column | Type |
| --- | --- |
| `tenant_key` | Text. The tenant key, or an empty string for a panel without tenants. |
| `resource` | Text. The resource name as registered with ActiveAdmin. |
| `record_id` | Text. The record's ID: a canonical integer or UUID, or the string key. |
| `user_pid` | Text. The signed-in author's PID. |
| `body` | Text. The comment, up to 4,000 characters. |
| `created_at` | Timestamp with time zone. |

- Index `(tenant_key, resource, record_id, id)` for loading a thread.
- Migrate the table in each data context that uses comments. `mount` checks the
  entity's columns.
- Keep resource names and record IDs stable. If you reuse IDs or rename resources,
  migrate or remove the comments too.

Readers of a live record see its comments. The rule given to `Resource::comments`
grants posting and removing your own. Permissions, row reach and read rules are
checked on every comment request. Comments are plain text. Set
`ActiveAdmin::user_name` to show names instead of PIDs.

The record page loads 50 at a time. With `ActiveAdmin::history`, the same timeline
shows recent edits and actions, omitting changes to fields you can't see,
conditionally visible fields and relationship values. Comments don't change the record
or create history events.
