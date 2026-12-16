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
