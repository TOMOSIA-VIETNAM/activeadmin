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

## Autosave

`autosave` saves the Edit form by itself once the user has stopped typing for
the given time. **Save** keeps working as before.

```rust
posts::resource().autosave(Duration::from_secs(3))
```

Beside the buttons the form says **Saving…**, then **Saved at 10:42**, or why
it couldn't save. Leaving the page asks first only if something isn't saved.

- Only the Edit page (and a `singleton`'s page) saves by itself: not a new
  record, a dialog, the split view or bulk edit.
- Each autosave is an ordinary update of the fields that changed, sent with the
  record's version. `authorize`, `rows`, field rules, validations and
  [edit conflicts](#edit-conflicts) apply. A refused value is shown under its
  field and isn't sent again until something changes; meanwhile the other
  changes aren't saved either. After a conflict, or once the user is signed out
  or no longer allowed, it stops.
- Passwords and [virtual inputs](records.md#inputs-that-arent-saved) are saved
  only by **Save**.
- With [drafts](#drafts-and-publishing), only a draft saves by itself. A
  published record is live, so it changes only with **Save**.
- With [steps](#steps), autosave saves what has changed without waiting for
  the step to be checked.
- It waits while a file is uploading and while someone else holds the
  [edit lock](#who-is-editing-a-record).

**What runs on every autosave**: `before_save`, `after_save`, `save_with`, link
hooks and [`updated` webhooks](webhooks.md), as for any save. Keep them quick
and safe to repeat. A file taken off a record is deleted as soon as that is
saved, and **Cancel** doesn't take back what was already saved.

**History and versions**: what one person changes while the form is open is
[one history entry](records.md#history), from the first value of each field to
the last, and one [version](records.md#versions). Reloading the page, or a
change by someone else in between, starts a new one.

`mount` refuses a zero delay, `autosave` with `confirm_on_save` or with nested
forms, and a form with no field it could save.

## Steps

Split a long form into steps that are filled in one at a time:

```rust
products::resource()
    .step("Basics", [Field::text("name").required(), Field::textarea("description")])
    .step("Pricing", [Field::number("price"), Field::number("cost")])
```

The form shows its steps with **Back** and **Next**. **Next** asks the server to
check the step, and nothing is written until **Save** on the last one, which
checks everything again and saves once, with hooks and history as usual. A
refused save opens the first step with an error. The open step is in the
address, so the browser's Back and Forward move between steps without losing
what's typed. On the record's page, each step is a
[panel](resources.md#panels-and-tabs), and [`section_nav`](resources.md#section-navigation)
lists them there; the form's own list of steps takes its place.

`step_with` takes a `Step` with the display options of a panel: `key` (for a
stable address such as `#sm-step-pricing`), `description`, `card`,
`visible_if` and `visible_when`:

```rust,ignore
use activeadmin::{Field, Step};

products::resource().step_with(
    Step::new("Pricing")
        .key("pricing")
        .description("Amounts before tax")
        .visible_if(|_ctx, pid| async move { is_manager(&pid).await })
        .fields([Field::number("price")]),
)
```

A step with nothing for this user to fill in is skipped. `visible_when`, on a
step or a field, looks at the saved record, so it skips steps only when editing.

- **New and duplicated records** go step by step: later steps open once the
  ones before have passed, and changing an earlier field means passing its step
  again. **Save** is on the last step; before it, **⌘S** means **Next**.
- **Saved records** open any step in any order, and **Save** is on all of them.
  **Next** still checks the step.
- **Quick create** and adding a related record show the same steps in the
  dialog, without changing the address.
- Records [edited along with this one](relations.md) appear on the last step.

**Next** applies permissions, row rules, field rules, references and
uniqueness. It runs no hooks, so what `before_save` refuses is said on saving.
A [`validate`](fields.md#rules-across-fields) rule gets a whole record, so on a new one it runs
on **Next** only once every field of the later steps has a value, and otherwise
on saving. A value that's `unique_within` a field of a later step is checked
when that step is.

`mount` refuses a field on the form that is in no step (tabs, panels, cards and
the sidebar may hold only what the form doesn't show), a step with nothing to
show, `page_header` with steps, and a field that `depends_on` one of a later
step.

Translate step names and descriptions as for panels, under
`resources.products.sections` and `resources.products.section_descriptions`.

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
use activeadmin::{SaveDestination, View};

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

## A button beside an input

`suffix_action` puts a button after a text, email or number input. Pressing it
sends what the form holds to your code, and the text or number you return
fills the field:

```rust
Field::text("sku").suffix_action("generate", "Generate", |action| async move {
    let name = action.values["name"].as_str().unwrap_or_default();
    Ok(format!("SKU-{}", name.to_uppercase()).into())
})
```

`action` has `ctx`, `user_pid`, `values` (the form's editable fields, by key)
and `record` (the id being edited, none on a New form). Return `Err("text")` to
show that text under the field.

Nothing is saved by the button: the value is saved with the form, through the
usual validation, hooks and history. The person must be allowed to create (New
form) or update (Edit form) the record, and the field must not be locked for
it. `mount` refuses a button on any other kind of field, on a read-only field,
or with no key or label (the key is letters, digits, `-` and `_`).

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
cargo activeadmin locks   # with your database running
```

That creates an `admin_locks` table and adds it to your panel:

```rust
use std::time::Duration;

ActiveAdmin::new("My App")
    .locks::<admin_locks::Entity, admin_locks::ActiveModel>()
    .resource(products::resource().lockable(Duration::from_secs(300)))
```

By hand, the table needs `resource`, `record_id` and `owner_pid` (text) and
`expires_at` (a timestamp with a time zone), and a unique index on
`(resource, record_id)`. The command adds it to a table it creates. For a table
made before, add it in a migration of your own, emptying the table first, since
two rows for one record would stop it:

```rust
m.get_connection()
    .execute_unprepared("DELETE FROM admin_locks")
    .await?;
m.create_index(
    Index::create()
        .name("idx-admin_locks-resource-record_id")
        .table(Alias::new("admin_locks"))
        .col(Alias::new("resource"))
        .col(Alias::new("record_id"))
        .unique()
        .to_owned(),
)
.await
```

Opening a record's form takes a lock on it, which the form keeps while it's open
and lets go of when it closes. A lock lapses after the time you gave (10 seconds
to a day) without a sign of life, so a closed laptop doesn't keep the record.
Whoever opens the record meanwhile sees who is editing it and can't save, until
they **take over**; the one who was editing is then told, and their save is
refused. Lists mark the records someone else is editing with a lock.

It is kept to the one record: saving or deleting it through the API is refused,
with status 422 and a message naming who has it, while someone else holds a live
lock (a bulk delete reports that record and goes on), and a take-over is noted
in the record's [history](records.md#history) as `take_over`. Only those who may
update the record, by the resource's rules and `authorize_record`, and have it
among their `rows`, can take a lock. A resource that isn't lockable is as
before.

This is separate from [edit conflicts](#edit-conflicts), which notice that a
record changed under you; use both if you like. `mount` refuses `lockable`
without `ActiveAdmin::locks`, a time outside that range, and a table without
those columns.

The lock is a row, one for each record, which the unique index sees to: of two
people who open the same record in the same instant, one gets it. Without the
index both may think they have it until the next sign of life settles it.

## Drafts and publishing

Keep a record as a draft until someone publishes it:

```rust
posts::resource()
    .drafts("status", "published_at")
    .field(
        Field::status("status")
            .neutral(&["draft"])
            .success(&["published"])
            .readonly(),
    )
    .field(Field::datetime("published_at").readonly())
```

`status` is a text column holding `draft` or `published`, and `published_at` a
timestamp column that may be empty. The panel writes both: it sets them when a
record is published, and clears `published_at` when it's taken back. Show them
with read-only fields, as above; `mount` refuses a field that edits either, and
columns that are missing or of the wrong kind.

A new record is a draft. Its form has **Save draft** and **Publish**; a
published record's has **Save** and **Unpublish**. Lists and pages show the
status like any other field, so the status badge, a filter or a scope tells them
apart.

To let only some users publish, and everyone who may edit save drafts:

```rust
posts::resource()
    .drafts("status", "published_at")
    .publish_if(|_ctx, pid| async move { is_editor(&pid).await })
```

Without it, anyone who may edit may publish. Without the right, the Publish
button isn't shown and the API answers 403.

Over the API, add `"_publish": true` or `false` to a `POST`, `PUT` or `PATCH`.
Without it a record's state is left as it is, so saving a published record's
text doesn't take it down. Whatever a request sends as `status` or
`published_at` is ignored. Each publishing and unpublishing is noted in the
record's [history](records.md#history), as `publish` and `unpublish`.

Drafts are only marked, not hidden: the panel lists all records, and your own
pages and API should show those with `status = 'published'`.

## Standalone page forms

Use a page form for a panel operation that has no backing model of its own.
Declare who can open and submit it, then pass validated inputs to a Rust
handler. ActiveAdmin supplies the panel context, user PID and locale.

```rust
use activeadmin::{ActiveAdmin, Field, Page, PageForm};

let settings = Page::new("settings", "Settings");
let message = Page::new("send-message", "Send a message")
    .subpage("settings")
    .authorize(|_, pid| async move { pid == "operator" })
    .form(
        PageForm::new(|request| async move {
            // Send the message or persist app settings using your app code.
            let _subject = &request.input["subject"];
            Ok(())
        })
        .field(Field::text("subject").required())
        .field(Field::textarea("body").required()),
    );
let panel = ActiveAdmin::new("Admin").page(settings).page(message);
```

A root page can organize subpages, render a form, or use the existing
scripted page API. The default sidebar lists root pages. The root and its children
show links to the children that the user can open. A child's own rule and
its root's rule both apply to the page and its form endpoints. A native form
page declares its own authorization rule and renders without a page script.

The initial field types are text, textarea, email, number, boolean, static
select, date, time and datetime. Use field defaults, validations,
`visible_if` and `editable_if` as for other panel inputs. The handler
receives only validated writable fields. Returning `Ok(())` shows a
translated confirmation. A handler error is logged on the server and the
panel shows a generic failure message. Translate labels and static choices
under `page_forms.<page>.fields.<field>` and
`page_forms.<page>.options.<field>.<value>` in the app's locale files.

### Prefill a page form from a record

Add `.prefill_from("orders", &[("name", "subject")])` to the form, then link to
`/admin/_pages/send-message?record=123`. Each pair maps a resource field
to a form field of the same kind. Without the record parameter, the form
opens with its ordinary defaults. Prefill opens only readable records and
copies only declared detail fields visible to the user on that record.
ActiveAdmin checks read access again on submission and passes the verified
record ID as `request.record_id`. The form itself makes no writes to the
source record.
