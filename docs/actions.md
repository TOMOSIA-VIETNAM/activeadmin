# Actions and bulk changes

Add your own buttons, such as Publish or Refund, that run Rust code on one record,
on records picked in a list, or on none. The last sections cover editing and
deleting many records at once.

## Actions

A button that publishes the selected records, or the one you're viewing:

```rust
use activeadmin::CustomAction;

products::resource().action(
    CustomAction::new("publish", "Publish", |ctx, ids| async move {
        publish(&ctx.db, &ids).await.map_err(|e| e.to_string())?;
        Ok(format!("Published {}", ids.len()))
    })
    .confirm(), // ask "are you sure?" first
)
```

The returned text is shown to the user, as success for `Ok` and as an error for
`Err`. Running an action needs `Update` permission; change it with
`.requires(Action::Delete)`. Translate the label at
`resources.products.actions.publish`.

To ask for input first, use `with_input` and add fields, checked like any other:

```rust
CustomAction::with_input("reject", "Reject", |ctx, ids, input| async move {
    let reason = input["reason"].as_str().unwrap_or_default();
    reject(&ctx.db, &ids, reason).await.map_err(|e| e.to_string())?;
    Ok("Rejected".into())
})
.field(Field::textarea("reason").required())
```

To know who pressed it, use `with_context`:

```rust
CustomAction::with_context("approve", "Approve", |action| async move {
    approve(&action.ctx.db, &action.ids, &action.user_pid)
        .await
        .map_err(|e| e.to_string())?;
    Ok("Approved".into())
})
```

`action` also has `locale`, the request `headers` (without credentials) and the typed
`input`.

### Using the ids

`ids` is a list of [`Id`](getting-started.md#uuid-ids), which goes straight into a
query: `Column::Id.is_in(ids)`. For a plain value use `id.as_i64()`, `id.as_uuid()`
or `id.as_str()` for [string ids](getting-started.md#string-ids). With a
[composite key](getting-started.md#composite-keys), read values with `id.parts()`.

### Multi-step actions and inputs

A `belongs_to` field picks a record in the action dialog, and its ID is in
`ActionContext::input`. Choices follow the target's read permission and row rules,
checked again on submit. `choices_where` narrows them.

Return `ActionResult::next(key, state)` to open another dialog:

```rust
use activeadmin::{ActionResult, CustomAction, Field};

products::resource()
    .action(
        CustomAction::with_result("prepare", "Choose category", |action| async move {
            Ok(ActionResult::next("review", action.input["category_id"].clone()))
        })
        .field(Field::belongs_to("category_id", "categories", "name").required())
        .then_action("review"),
    )
    .action(
        CustomAction::with_result("review", "Review selection", |action| async move {
            let note = &action.files["note"];
            Ok(ActionResult::success(format!(
                "Reviewed {} records for category {} with {}",
                action.ids.len(), action.state, note.name
            )))
        })
        .field(Field::file("note").accept(&[".txt"]).required())
        .follow_up(),
    )
```

- Declare each next step with `then_action`, and mark its target `follow_up`. A
  follow-up opens only from another action on the resource.
- The server keeps state and selected ids for 15 minutes. A step runs once, by the
  same user, after rechecking permissions and conditions.
- A validation error before the handler runs leaves the step open to correct. A
  restart clears pending steps.

**Files.** A `File` input is sent when the action runs: its safe name is in
`action.input`, and name and bytes in `action.files`. The panel checks size, types
and upload rule; your handler decides whether to store it. File inputs and
multi-step actions run in the foreground. `mount` checks relationship targets and
transitions.

### Run from a related list or link

In a `has_many` panel, actions get `ActionContext::parent`: the parent resource, its
record ID and the child's relation key. The server checks access to the parent and
association, and that every selected record still belongs there. Follow-up steps
keep and recheck it.

`.in_association("categories", "category_id")` offers an action only in that related
list; `mount` checks the panel exists. Elsewhere, a regular action has no parent.

You can also link to an action, from a menu or dashboard:
`/admin/products/action/publish?ids=1,2` opens its confirmation dialog, and the older
`/admin#/products/action/publish?ids=1,2` still works. The link only opens the
dialog; submitting checks permissions as usual. Standalone actions also work with the
menu and dashboard action declarations.

### When and for whom

```rust
use activeadmin::View;

CustomAction::new("publish", "Publish", publish)
    .only_when(|post| post["status"] == "draft")
    .allowed_if(|ctx, user_pid| async move { is_editor(&ctx, &user_pid).await })
    .visible_on(View::Show)
```

| Call | Effect |
|---|---|
| `only_when` | Looks at each stored record. The button is hidden where it doesn't apply, records it doesn't apply to are skipped and counted, and a run with none left is refused. The record isn't locked, so check in your code what must hold. |
| `allowed_if` | Who gets the button and may run it, on top of `requires`. |
| `visible_on` | Only above the list (`View::Index`) or only on the record page (`View::Show`). Not a permission. |

### Ones that are hard to undo

```rust
CustomAction::new("purge", "Purge", purge)
    .destructive()           // a red button, and it asks before running
    .confirm_text("PURGE")   // which also has to be typed, exactly
```

Each works without the other. The dialog says how many records it will run on, and
the server refuses a run without the right text. The text guards against slips, not
people, since it's on screen: `requires` and `allowed_if` decide who may run it.

### The dialog

```rust
CustomAction::new("send", "Send email", send)
    .description("Customers get it at once, and it can't be taken back.")
    .confirm_label("Send now")
    .wide()
    .closes_on_backdrop()
```

`description` and `confirm_label` make the action ask first. `wide` suits long forms.
`closes_on_backdrop` closes on an outside click, losing what was typed. Both need an
action with a dialog. Translate at `resources.products.action_descriptions.send` and
`resources.products.action_confirm_labels.send`.

## Action feedback

Send several notices with `with_result`:

```rust
Ok(ActionResult::new()
    .succeed("Orders checked")
    .info("The report is ready")
    .warn("One order needs review")
    .error("One notification could not be delivered"))
```

`.error(...)` reports a problem within a completed run; return `Err(message)` for a
failed run. An empty result shows nothing, and `.silent()` clears notices, which you
can combine with a redirect or download. Severity labels are localized; use
`ActionContext::locale` for your text.

Notices follow redirects within the panel. The jobs panel shows the latest
successful batch's notices beside progress and failed batches.

## Send back a file or a page

```rust
use activeadmin::{ActionResult, CustomAction};

CustomAction::with_result("invoice", "Invoice", |action| async move {
    let pdf = invoice(&action.ctx.db, &action.ids).await.map_err(|e| e.to_string())?;
    Ok(ActionResult::success("Made").download("invoice.pdf", pdf))
})
```

`with_result` gets the same `ActionContext` as `with_context`.

- `.download(name, bytes)` saves a file in the browser, up to 10 MiB since it
  travels in the reply.
- `.redirect(to)` opens a page: `/admin/orders/12` shows that record with your
  message, an `http(s)` address leaves the panel, and others are refused.

The action has run either way; if the result can't be used, the user is told and the
log says why. The list or record reloads after every successful run.

## In the background

Queue a slow action, or one over many records, so it doesn't time out:

```rust
CustomAction::new("reindex", "Reindex", |ctx, ids| async move {
    reindex(&ctx.db, &ids).await.map_err(|e| e.to_string())?;
    Ok(format!("Reindexed {}", ids.len()))
})
.chunk(500) // or just `.in_background()`
```

The panel answers "Queued: Reindex." and a box at the bottom right shows progress.
**Cancel** stops after the current batch. When done, the list reloads and the box
stays until you dismiss it. Translate it with the `jobs.*` locale keys.

**Batches**

- `chunk(n)` calls `run` once per `n` records, in order. Without it, one batch. `n`
  is 1 to 10,000.
- A batch that fails, by `Err` or panic, is recorded with its reason, and the next
  goes on. Its records aren't in history; successful ones are.
- Up to 10,000 records can be picked instead of 500. Past 500, only such actions are
  offered, not bulk edit or delete.
- Permissions, `allowed_if`, `rows` and `only_when` are decided when the button is
  pressed, not again per batch.

**Limits**

- Jobs run in the server process: a restart ends them, and what they did stays.
- Finished jobs are kept in memory for an hour, and each user sees only their own.
  The panel polls once a second while any runs.
- A file or page returned in `ActionResult` has nobody to go to and is dropped.
- `mount` refuses a `chunk` of 0 or over 10,000, or on a `standalone` action, which
  has no records to split. A `standalone` one can still be `in_background`, as one
  batch.

## Without a record

For an import or sync that runs on no record:

```rust
CustomAction::with_context("sync", "Sync", |action| async move {
    sync(&action.ctx, &action.user_pid).await.map_err(|e| e.to_string())?;
    Ok("Synced".into())
})
.standalone()
```

The button is at the top of the list. It takes inputs, confirmation and `requires`
(`Update` by default), but not `only_when` or `visible_on`. History is per record, so
these runs aren't recorded, and [`rows`](permissions.md) doesn't limit what your code
touches.

## Action icons and groups

```rust
products::resource()
    .action(publish().icon("📤"))
    .action_divider()
    .action(archive().icon("inbox"))
```

`.icon()` takes an emoji or built-in icon. Two or more actions in one place are
grouped under **Actions**; a single one gets its own button. Dividers show between
visible groups, after permissions, views and selection. Each must separate two groups
of declared actions, and a blank icon or bad divider fails at `mount`.

## Edit many at once

Say which fields may be changed on many records together:

```rust
products::resource().bulk_editable(&["status", "category_id", "price"])
```

Select rows, press **Edit**, tick what to change and save. Each record saves as if
edited alone, so permissions, `rows`, validations, hooks and history apply. Records
that can't take the change are listed with why, and the rest are saved.

Read-only, `unique`, password, file and rich text fields can't be listed. One edit
covers up to 500 records.

## Delete many at once

Anyone who may delete can select rows and press **Delete**. Each record is deleted as
if alone, so permissions, `rows`, hooks, history and [the trash](records.md#trash)
apply, and a record still in use stays. What couldn't go is listed with why. One go
covers up to 500 records.
