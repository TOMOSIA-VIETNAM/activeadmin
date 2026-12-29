# Forms

The New and Edit forms are built from the resource's [fields](fields.md), with
nothing extra to declare. This page covers how they save, how to split a long one
and what happens when two people edit the same record.

## Saving

**Save** stays in view however long the form is, and **⌘S** (**Ctrl S**) saves
too. Leaving with unsaved changes asks first.

To ask before every create or edit is submitted:

```rust
products::resource().confirm_on_save()
```

The prompt also appears on keyboard submission and when you overwrite after an edit
conflict. Cancel or Escape keeps editing. It applies to forms only: API clients and
inline edits save as before.

## Autosave

Save the Edit form once the user stops typing:

```rust
posts::resource().autosave(Duration::from_secs(3))
```

Beside the buttons the form says **Saving…**, then **Saved at 10:42**, or why it
couldn't save. **Save** works as before, and leaving asks only if something isn't
saved.

**Where it applies**

- Only the Edit page and a `singleton`'s page: not a new record, dialog, split view
  or bulk edit.
- With [drafts](#drafts-and-publishing), only drafts. A published record is live, so
  it changes only with **Save**.
- With [steps](#steps), it saves changes without waiting for the step to be checked.
- It waits while a file uploads and while someone else holds the
  [edit lock](#who-is-editing-a-record).
- Passwords and [virtual inputs](records.md#inputs-that-arent-saved) are saved only
  by **Save**.

**Each autosave is an ordinary update** of the changed fields, with the record's
version, so `authorize`, `rows`, field rules, validations and
[edit conflicts](#edit-conflicts) apply. A refused value shows under its field and
isn't sent again until something changes; meanwhile other changes aren't saved.
After a conflict, sign-out or loss of permission, it stops.

So `before_save`, `after_save`, `save_with`, link hooks and
[`updated` webhooks](webhooks.md) run every time. Keep them quick and safe to
repeat. A file removed from a record is deleted once saved, and **Cancel** doesn't
undo what was saved.

**History:** one person's changes while the form is open make
[one history entry](records.md#history), from each field's first value to its last,
and one [version](records.md#versions). A reload, or someone else's change in
between, starts a new one.

`mount` refuses a zero delay, `autosave` with `confirm_on_save` or nested forms, and
a form with no field it could save.

## Steps

Split a long form into steps filled in one at a time:

```rust
products::resource()
    .step("Basics", [Field::text("name").required(), Field::textarea("description")])
    .step("Pricing", [Field::number("price"), Field::number("cost")])
```

The form shows **Back** and **Next**. **Next** has the server check the step.
Nothing is written until **Save** on the last step, which checks everything again
and saves once, with hooks and history.

- A refused save opens the first step with an error.
- The open step is in the address, so Back and Forward move between steps without
  losing what you typed.
- On the record page each step is a [panel](resources.md#panels-and-tabs), and
  [`section_nav`](resources.md#section-navigation) lists them. On the form, the list
  of steps takes its place.

### Step options

`step_with` takes a `Step` with a panel's options: `key` (a stable address such as
`#sm-step-pricing`), `description`, `card`, `visible_if` and `visible_when`:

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

A step with nothing for this user to fill in is skipped. `visible_when`, on a step
or field, looks at the saved record, so it only skips steps when editing. Translate
names and descriptions as for panels, under `resources.products.sections` and
`resources.products.section_descriptions`.

### How people move through them

| Record | Behaviour |
|---|---|
| New or duplicated | Step by step: later steps open once earlier ones pass, and changing an earlier field means passing its step again. **Save** is on the last step; before it, **⌘S** means **Next**. |
| Saved | Any step, any order, **Save** on all of them. **Next** still checks. |

Quick create and adding a related record show the same steps in the dialog, without
changing the address. Records [edited along with this one](relations.md) are on the
last step.

### What Next checks

**Next** applies permissions, row rules, field rules, references and uniqueness. It
runs no hooks, so what `before_save` refuses is reported on saving.

- A [`validate`](field-rules.md#rules-across-fields) rule needs a whole record. On a new
  one it runs on **Next** only once every later field has a value, else on saving.
- A `unique_within` value depending on a later step's field is checked at that step.

`mount` refuses a form field in no step (tabs, panels, cards and sidebar may only
hold what the form doesn't show), an empty step, `page_header` with steps, and a
field that `depends_on` one of a later step.

## Long lists

A `Field::select` or `CustomFilter::select` with more than 15 options gets a box to
type in, matching any part of a label. `belongs_to` and many-to-many do too once
there are many records.

## Duplicate a record

```rust
products::resource()
    .duplicable()
    .duplicate_except(&["status"])   // optional
```

**Duplicate**, on a record and its row, opens a new-record form filled in from it.
Nothing is created until you save, and saving is an ordinary create: `Create`
permission, `rows`, validations, hooks and history apply.

`unique` fields, passwords, read-only fields and fields not on the form start as on
any new record. Many-to-many choices are copied, `has_many` records aren't. A copied
file is the same file, kept until no record holds it.

## Prefill a new record

Let links from your pages, emails or dashboards fill in fields:

```rust
products::resource().prefillable(&["status", "category_id"])
```

`/admin/products/new?v.status=draft&v.category_id=3` opens the form with both filled
in. Give many-to-many ids comma-separated (`v.tags=1,2`), and booleans as `true` or
`false`.

Other fields are ignored, as are values a field can't hold. Saving is an ordinary
create.

Anyone can write such a link, so name only what's harmless to save without a second
look. Passwords, files, formatted text and fields the form can't write stop `mount`.

## After saving

Choose where the form goes after saving:

```rust
use activeadmin::{SaveDestination, View};

products::resource()
    .after_save_go_to(View::Index)
    .after_update_go_to(SaveDestination::Edit)
```

`.after_create_go_to()` and `.after_update_go_to()` set one each. Both take
`View::Index`, `View::Show`, `SaveDestination::Edit` or
`SaveDestination::path("/moderation")`.

- Index returns to the resource's last list, filters included.
- A custom path stays on your app and may have a query. `mount` rejects other sites
  and `View::Export`.
- Without a destination, you get the saved record, or the parent after adding a
  related item.

**Save and create another** on a new or duplicate form opens a fresh one, whatever
the destination. It keeps the parent of a related record, and starts from defaults
without copied or prefilled values.

## A button beside an input

Add a button, such as **Generate**, after a text, email or number input:

```rust
Field::text("sku").suffix_action("generate", "Generate", |action| async move {
    let name = action.values["name"].as_str().unwrap_or_default();
    Ok(format!("SKU-{}", name.to_uppercase()).into())
})
```

It sends what the form holds to your code, and the text or number you return fills
the field. `action` has `ctx`, `user_pid`, `values` (editable fields by key) and
`record` (the id, none on New). Return `Err("text")` to show it under the field.

The button saves nothing: the value saves with the form. The user needs create (New)
or update (Edit) permission, and the field must not be locked for them. `mount`
refuses it on other kinds, read-only fields, or with no key or label (keys are
letters, digits, `-` and `_`).

## Edit conflicts

Two people edit one record, and the second save silently undoes the first. Name a
column that tells versions apart to prevent that:

```rust
products::resource().lock_version("updated_at")
```

The second person is told what changed, and chooses to load that version or save
theirs over it.

- The column is a timestamp set on every save, or an integer counted up. The panel
  writes it, so the form can't edit it.
- In the API, records come with `_version`. Send it back with `PUT` or `PATCH`: an
  outdated one is a 409, and without it nothing is checked.
- Only changes that move the column are noticed. If your code writes the table,
  custom actions included, move it too.

## Who is editing a record

To keep others out while someone edits, rather than telling them afterwards:

```sh
cargo activeadmin locks   # with your database running
```

This creates an `admin_locks` table and adds it to your panel:

```rust
use std::time::Duration;

ActiveAdmin::new("My App")
    .locks::<admin_locks::Entity, admin_locks::ActiveModel>()
    .resource(products::resource().lockable(Duration::from_secs(300)))
```

Opening a record's form takes a lock, held while the form is open. It lapses after
the time you give (10 seconds to a day) without a sign of life, so a closed laptop
doesn't keep the record.

- Others see who is editing and can't save until they **take over**. The first
  editor is told, and their save is refused.
- Lists mark records someone else is editing with a lock.
- API save or delete of a locked record is a 422 naming the holder; a bulk delete
  reports it and continues. A take-over goes in [history](records.md#history) as
  `take_over`.
- Only people who may update the record (resource rules and `authorize_record`) and
  have it in their `rows` can lock it.

This is separate from [edit conflicts](#edit-conflicts), and you can use both.
`mount` refuses `lockable` without `ActiveAdmin::locks`, a time outside that range,
and a table without the columns.

### The locks table

The table needs `resource`, `record_id` and `owner_pid` (text), `expires_at`
(timestamp with time zone) and a unique index on `(resource, record_id)`, which
guarantees one holder when two people open a record at once. Without it both may
think they have it until the next sign of life.

The command creates the index. For an older table, add it in your own migration,
emptying the table first since two rows for one record would stop it:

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
nullable timestamp. The panel writes both, setting them on publish and clearing
`published_at` on unpublish. `mount` refuses a field that edits either, and missing
or wrong-type columns.

A new record is a draft, with **Save draft** and **Publish**. A published one has
**Save** and **Unpublish**. A badge, filter or scope on the status tells them apart.

To let only some users publish:

```rust
posts::resource()
    .drafts("status", "published_at")
    .publish_if(|_ctx, pid| async move { is_editor(&pid).await })
```

Without it, anyone who may edit may publish. Without the right, the button is
hidden and the API answers 403.

In the API, add `"_publish": true` or `false` to `POST`, `PUT` or `PATCH`. Without
it the state is unchanged, so editing published text doesn't unpublish it. Sent
`status` or `published_at` values are ignored. Publishing and unpublishing go in
[history](records.md#history).

Drafts are only marked, not hidden: your own pages and API should show records with
`status = 'published'`.

## Standalone page forms

Make a form for something with no model, such as sending a message:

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

Your handler gets only validated, writable fields, with the panel context, user PID
and locale. `Ok(())` shows a translated confirmation; an error is logged and the
user sees a generic message.

- Fields can be text, textarea, email, number, boolean, static select, date, time
  and datetime, with defaults, validations, `visible_if` and `editable_if`.
- Translate under `page_forms.<page>.fields.<field>` and
  `page_forms.<page>.options.<field>.<value>`.
- A root page can group subpages, render a form or use the scripted page API. The
  sidebar lists root pages, which link to the children you may open.
- A child's rule and its root's both apply to the page and its endpoints. A form page
  declares its own rule and needs no script.

### Prefill a page form from a record

```rust
.prefill_from("orders", &[("name", "subject")])
```

Each pair maps a resource field to a form field of the same kind. Link to
`/admin/_pages/send-message?record=123`. Without the parameter the form opens with
its defaults.

Only readable records prefill, with only the detail fields visible to the user.
Read access is checked again on submit, and the verified ID is
`request.record_id`. The form writes nothing to the source record.
