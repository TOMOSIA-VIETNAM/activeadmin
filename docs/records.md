# Hooks, trash and history

## Hooks

Run your own code around saving and deleting. Every hook knows who is signed
in.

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

`values` holds the columns about to be written, already checked against the
form; a `PATCH` holds only the ones sent. `before` is the record as stored, or
`None` for a new one. `set` can write any column of the table, whether or not it
is a field. Returning `Err("…")` saves nothing and shows the message on the form. To put the message
under a field, call [`refuse`](fields.md#rules-across-fields) instead.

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

Hooks run when the panel creates, edits or deletes a record, not for custom
actions. For rules that must hold however a row is written, use SeaORM's
`ActiveModelBehavior`.

## Inputs that aren't saved

A form can ask for something the table has no column for:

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

It's on the create and edit forms only, not in the list, on a record's page, in
exports or in the history. `required`, `validate`, `default`, `help` and
[field permissions](permissions.md) work as on any field. `before_save`,
`after_save` and `save_with` read what was typed from `inputs`, and the
resource's own [`validate`](fields.md#rules-across-fields) sees it too. When
editing, the form sends only what changed, so an unchecked box is absent; ticking
just that box writes nothing and still runs the hooks.

A virtual password is handed over as typed. It can't be compared with a stored
one, which is hashed by then.

## Saving and deleting your own way

A hook runs around the write. To replace the write itself, say to go through a
service, or to cancel an order rather than remove it:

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

Forms, edits in the list, bulk edits and bulk deletes all go through them. Before
they run, the panel has checked who may, `rows`, locked fields and the form, and
has run `before_save` or `before_delete`. An `Err` is shown to the user.

`save_with` returns the id of the record it saved. Write every value it gets, a
`lock_version` among them; many-to-many choices are saved by the panel. The panel
can't keep what you write inside [`rows`](permissions.md): a record saved out of
the user's reach stays saved, and they are told so.

`destroy_with` isn't run while other records point at the one being deleted, and
removing many-to-many links is up to it. If the record is still there afterwards,
it goes into the history as an edit and `after_delete` doesn't run. With a
[trash](#trash), deleting still moves a record there, and `destroy_with` replaces
deleting it for good.

## Trash

To make deleting undoable, name a nullable timestamp column:

```rust
products::resource().soft_delete("deleted_at")
```

Deleting then only sets the column. The list gets a **Trash** button, where
records can be restored or deleted forever, one at a time or many at once.

Records in the trash are left out of lists, search, exports, `has_many` lists
and dropdowns, and can't be edited or acted on. Records that already point at
one keep doing so.

Only deleting forever removes files, and is refused while other records still
use this one. Until then, a record in the trash still counts for `unique`.

Restoring needs `Update`, deleting forever needs `Delete`. The delete hooks run
both times; in `before_delete`, the column tells which it is.

Over the API: `GET ...?trashed=1` lists the trash, `POST .../{id}/restore`
restores, and `DELETE .../{id}?forever=1` deletes for good.

Queries you write yourself, such as dashboard cards, still see everything.

## Undo a delete

Hold a delete back for a few seconds, with a message that has an **Undo**
button:

```rust
products::resource().undoable_delete()        // 8 seconds
products::resource().undoable_delete_for(20)  // 1 to 60
```

Deleting from a list, from a record's page, and in bulk then sends nothing at
once: the rows are hidden (and not counted), and the message offers Undo. If
the user takes it, the rows are back and nothing was sent. If they don't, the
usual delete is sent when the time is up, also with a [trash](#trash) (deleting
forever from the trash isn't held). Closing the tab or leaving the panel before
that goes ahead with it, and so does leaving the page the delete was made on.

The request is the ordinary one, so who may delete, the hooks, `destroy_with`
and the [history](#history) are all as for any delete. What they refuse reaches
the user when the time is up, not when they asked. The API doesn't wait: a
`DELETE` there deletes at once. `mount` refuses a wait of less than 1 or more
than 60 seconds.

## History

See who changed what, and when:

```sh
cargo activeadmin history   # with your database running
```

That creates an `admin_changes` table and adds it to your panel:

```rust
ActiveAdmin::new("My App")
    .history::<admin_changes::Entity, admin_changes::ActiveModel>()
    .user_name(user_name) // async fn(Context, user_pid: String) -> Option<String>
```

`user_name` also supplies the fallback name for the signed-in user's
[account menu](customization.md#account-profiles-and-staff-roles).

Each record's page then lists its last 50 events: created, edited (with the old
and new values), or an action run on it. A password is only noted as changed.
Deleting a record keeps its events in the table; the [audit log](#audit-log)
shows them. What your own code changes is recorded only if it
[says so](#changes-made-by-your-own-code).

Records with UUID or string ids need `subject_id` to be a string column. The command makes
it one; a table made by an earlier version has a number there, so change its
type first.

### Undoing an edit

An edit in the history has an **Undo** button for users who may edit the record.
It puts back the fields that edit changed, as a new edit: the same permissions,
validations and hooks apply, and the history gets the change and a line saying
it was an undo.

It only goes through while those fields still hold what the edit left there. If
someone has changed one of them since, the panel says so and nothing is saved,
so an undo never takes a later edit with it. Other fields can have changed.

There is no button on an edit that touched a password, a file, rich text, a
location or a field the user can't both see and edit. To bring back a whole
record as it was, use [versions](#versions).

### Audit log

One page with what happened across all resources, newest first, to filter by
person, resource, event and day:

```rust
ActiveAdmin::new("My App")
    .history::<admin_changes::Entity, admin_changes::ActiveModel>()
    .audit_log(|ctx, pid| async move { is_auditor(&ctx, &pid).await })
```

Without `audit_log` there is no such page. Someone it allows still sees only
events of resources they may read, about rows they may reach, with the fields
they may see. A deleted record has no row left to check, so its events are shown
only to users whose `rows` is `Rows::All`, and not at all on a resource with an
`authorize_record` rule.

### What deleted records held

A deletion is noted without the record's values. To keep them in the history:

```rust
ActiveAdmin::new("My App")
    .history::<admin_changes::Entity, admin_changes::ActiveModel>()
    .keep_deleted_values()
```

Think about it before turning this on: deleting a record then no longer removes
its data from your database. Passwords are never kept. Records that go to the
trash are still there, so nothing extra is kept for them.

### Changes made by your own code

The panel only sees what goes through it. A job or an endpoint of yours that
changes records can add to the same history:

```rust
use activeadmin::Change;

Change::new("products", product.id, "update") // the database table, the row
    .by("price-sync")                         // a user's pid, or the job's name
    .field("price", old_price, new_price)
    .record::<admin_changes::Entity, admin_changes::ActiveModel>(&ctx.db)
    .await?;
```

The action is `create`, `update` or `delete`. Use `.secret("column")` for a
column whose values shouldn't be kept.

With [autosave](forms.md#autosave), the saves of one editing session share one
entry, dated when the session first saved. A field put back to its first value
drops out of it, and the entry stays even when nothing is left. To add to it,
the panel keeps the session's id under `_autosave` in the entry's `changes`
(and in a version's `snapshot`); skip that key if you read the tables yourself.

## Versions

History says what changed; versions let you see a record as it was, compare two,
and go back to one:

```sh
cargo activeadmin versions   # with your database running
```

That creates an `admin_versions` table and adds it to your panel:

```rust
ActiveAdmin::new("My App")
    .versions::<admin_versions::Entity, admin_versions::ActiveModel>()
    .resource(posts::resource().versions(50))
```

By hand, the table needs `resource`, `record_id` and `user_pid` (text),
`snapshot` (JSON) and `created_at` (a timestamp).

Every save through the panel or the API keeps what the record's form fields held,
up to the number you gave: the oldest go when there are more. A save that changes
nothing adds none, and a record that was saved before this was on gets its
earlier state kept as a first version, by no one, when it's first saved.

The record's page then has **Versions**: pick any two, or one and the record as
it is, to see what changed, and **Go back to this version** to save it over the
record. Going back is an edit like any other: it checks the same rules and runs
the same hooks, so a version that wouldn't pass today is refused with the reason,
the history notes it as `restore_version`, and what the record held before stays
as a version, so going back can be undone.

- Only fields the form edits are kept. Files, passwords, computed fields and
  read-only fields, such as those [drafts](forms.md#drafts-and-publishing) keep,
  aren't in a version, so going back doesn't touch them. Files are left out so a
  version never points at one that has been deleted; so is a
  [repeater](fields.md#repeater) or [blocks](fields.md#blocks) with files among
  their items.
- Seeing versions takes `Read`, going back takes `Update`, both on the record
  (`authorize`, `rows`). Fields a user can't see are left out of what they
  compare, and out of what going back writes for them.
- Versions belong to the resource, not the table: two resources on one table
  keep their own.
- A record that's deleted leaves its versions in the table, though there's no
  page to show them.

`mount` refuses `versions` without `ActiveAdmin::versions`, a number outside 1
to 500, and a table without those columns.

## Deletion confirmation

Before permanently deleting one or more records, the panel shows how many
records point to the selection through declared `belongs_to` or many-to-many
fields. Each referring row counts once per table. The count covers the
records and fields the administrator can read. The panel reports additional
restricted dependencies without their counts or resource names.

The check also runs before **Delete forever** in the trash. The delete
operation checks the current links again when confirmed.

## Record comments and timeline

Register the app's comment entity with `ActiveAdmin::comments`, then enable
comments on each resource that needs them.

```rust
let panel = ActiveAdmin::new("Admin")
    .comments::<admin_comments::Entity, admin_comments::ActiveModel>()
    .resource(
        orders::resource().comments(|_, pid| async move { pid == "operator" }),
    );
```

The comment table needs an auto-incrementing integer primary key `id` and
the following non-null columns.

| Column | Type |
| --- | --- |
| `tenant_key` | Text. The tenant key, or an empty string for a panel without tenants. |
| `resource` | Text. The resource name as registered with ActiveAdmin. |
| `record_id` | Text. The record's ID: a canonical integer or UUID, or the string key. |
| `user_pid` | Text. The signed-in author's PID. |
| `body` | Text. The comment, up to 4,000 characters. |
| `created_at` | Timestamp with time zone. |

Index `(tenant_key, resource, record_id, id)` for loading a thread. Migrate
the table in each data context where the panel uses comments. ActiveAdmin checks
the entity's column declarations at mount. Keep resource names and record
IDs stable. If your app reuses IDs or renames resources, migrate or remove
the corresponding comments as part of that operation.

Readers of a live record can see its comments. The rule passed to
`Resource::comments` grants posting and removing one's own comments.
ActiveAdmin checks resource permissions, row reach and record read rules on
every comment request. Comments are displayed as plain text. Configure
`ActiveAdmin::user_name` to show author names instead of their PIDs.

The detail page loads 50 comments at a time. If the panel already uses
`ActiveAdmin::history`, the same timeline includes its recent edits and
actions. The timeline omits changes for fields the reader cannot see,
conditionally visible fields and relationship field values. Comment
activity does not change the record or create an audit history event.
