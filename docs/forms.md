# Forms

## Saving

A form's **Save** stays in view however long it is, and **⌘S** (**Ctrl S**)
saves too. Leaving a form with unsaved changes asks first.

Enable `.confirm_on_save()` to ask before submitting a create or edit form:

```rust
products::resource().confirm_on_save()
```

The prompt also appears for keyboard submission and when you choose to
overwrite after an edit conflict. Cancel or press Escape to keep editing.
This setting applies to the resource's forms. API clients and inline edits
use their existing save behavior.

## Long lists

A `Field::select`, or a `CustomFilter::select`, with more than 15 options gets a
box to type in, matching any part of a label. `belongs_to` and many-to-many do
the same once there are many records.

## Duplicate a record

```rust
products::resource()
    .duplicable()
    .duplicate_except(&["status"])   // optional
```

**Duplicate**, on a record and on its row, opens the form for a new one filled
in from it. Nothing is created until the user saves, and saving is an ordinary
create: the `Create` permission, `rows`, validations, hooks and history apply.

`unique` fields, passwords, read-only fields and fields left off the form start
as they would on any new record. Many-to-many
choices are copied; the records of a `has_many` aren't. A copied file is the same
file, which stays until no record holds it.

## Prefill a new record

Name the fields a link may fill in, for links from your own pages, emails or
dashboards:

```rust
products::resource().prefillable(&["status", "category_id"])
```

`/admin/products/new?v.status=draft&v.category_id=3` then opens the form with
both filled in. Give many-to-many ids with commas between them
(`v.tags=1,2`), and a boolean as `true` or `false`.

Other fields are ignored, as is a value the field can't hold. Nothing is
created until the user saves, and saving is an ordinary create: the `Create`
permission, `rows`, validations, hooks and history apply.

Anyone can write such a link, so name only what's harmless to save without a
second look. Passwords, files, formatted text and fields the form can't write
stop `mount`.

## After saving

Choose where the form goes after a successful save:

```rust
use stationmaster::{SaveDestination, View};

products::resource()
    .after_save_go_to(View::Index)
    .after_update_go_to(SaveDestination::Edit)
```

Use `.after_create_go_to()` or `.after_update_go_to()` to set just one
destination. Both accept `View::Index`, `View::Show`,
`SaveDestination::Edit` or `SaveDestination::path("/moderation")`. Index
returns to the last list for the resource, including its filters. A custom
path stays on the host application and may include a query. Mount rejects
addresses for another site and `View::Export`.

Without a destination, the form opens the saved record, or the parent
record after adding a related item. An explicit destination overrides this
default.

**Save and create another** on a new or duplicate form opens a fresh form
after saving, regardless of the configured destination. When adding a
related record, the new form keeps its parent. It starts from the usual
defaults without reusing copied values or one-off prefills.

## Edit conflicts

Two people open the same record; both save. Without this, the second save
silently undoes the first. Name a column that tells versions apart:

```rust
products::resource().lock_version("updated_at")
```

The second person is then told what changed while they were editing, and chooses
to load that version or save theirs over it.

The column is a timestamp, set on every save, or an integer, counted up on every
save. The panel writes it, so it can't be a field the form edits.

Over the API, records come with `_version`. Send it back with a `PUT` or `PATCH`
and an out-of-date one is refused with status 409; without it nothing is
checked.

Only changes that move the column are noticed. If your own code writes the
table, custom actions included, have it move the column too.

## Who is editing a record

To keep a second person out while someone is editing, instead of telling them
afterwards, make the resource lockable:

```sh
cargo stationmaster locks   # with your database running
```

That creates an `admin_locks` table and adds it to your panel:

```rust
use std::time::Duration;

Station::new("My App")
    .locks::<admin_locks::Entity, admin_locks::ActiveModel>()
    .resource(products::resource().lockable(Duration::from_secs(300)))
```

By hand, the table needs `resource`, `record_id` and `owner_pid` (text) and
`expires_at` (a timestamp with a time zone).

Opening a record's form takes a lock on it, which the form keeps while it's open
and lets go of when it closes. A lock lapses after the time you gave (10 seconds
to a day) without a sign of life, so a closed laptop doesn't keep the record.
Whoever opens the record meanwhile sees who is editing it and can't save, until
they **take over**; the one who was editing is then told, and their save is
refused. Lists mark the records someone else is editing with a lock.

It is kept to the one record: saving through the API is refused, with status 422
and a message naming who has it, while someone else holds a live lock, and a
take-over is noted in the record's [history](records.md#history) as `take_over`.
Only those who may update the resource, and the record is among their `rows`,
can take a lock. A resource that isn't lockable is as before.

This is separate from [edit conflicts](#edit-conflicts), which notice that a
record changed under you; use both if you like. `mount` refuses `lockable`
without `Station::locks`, a time outside that range, and a table without those
columns.

The lock is a row, taken without a transaction: two people who open the same
record in the same instant may both think they have it, and the next sign of
life settles it.
