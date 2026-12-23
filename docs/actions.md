# Actions and bulk changes

## Actions

Buttons that run your own code on the records picked in the list, or on the one
being viewed:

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

To ask for something first, use `with_input` and add fields. They're checked
like any other, and arrive by key:

```rust
CustomAction::with_input("reject", "Reject", |ctx, ids, input| async move {
    let reason = input["reason"].as_str().unwrap_or_default();
    reject(&ctx.db, &ids, reason).await.map_err(|e| e.to_string())?;
    Ok("Rejected".into())
})
.field(Field::textarea("reason").required())
```

To know who pressed the button, use `with_context`:

```rust
CustomAction::with_context("approve", "Approve", |action| async move {
    approve(&action.ctx.db, &action.ids, &action.user_pid)
        .await
        .map_err(|e| e.to_string())?;
    Ok("Approved".into())
})
```

It also has `locale`, the request's `headers` (without its credentials) and
what was typed, as `input`.

`ids` is a list of [`Id`](getting-started.md#uuid-ids), which goes straight into a query:
`Column::Id.is_in(ids)`. Where you need the plain value, use `id.as_i64()` or
`id.as_uuid()`, or `id.as_str()` for [string ids](getting-started.md#string-ids).
A table with a [composite key](getting-started.md#composite-keys) reads each value
with `id.parts()` instead.

The returned text is shown to the user, as success for `Ok` and as an error for
`Err`. Running an action needs the `Update` permission; change that with
`.requires(Action::Delete)`. Translate its label with
`resources.products.actions.publish`.

### Multi-step actions and inputs

Use a `belongs_to` field to choose a record in an action dialog. The ID is
available by field key in `ActionContext::input`. Choices use the target
resource's read permission and row restrictions, and the server checks the
chosen ID again when the form is submitted. Add `choices_where` to narrow
the choices for this input.

Return `ActionResult::next(key, state)` to open the next dialog:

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

Declare each possible next step with `then_action` and mark its target
`follow_up`. Follow-up actions open from another action on the same resource.
The server keeps the state and selected record IDs for up to 15 minutes. A
step can run once, by the same signed-in user, after rechecking permissions
and conditions. Validation errors before the handler runs leave the step
available for correction. A restart clears pending steps.

A `File` input is sent when the action runs. Its safe filename is in
`action.input` and its filename and bytes are in `action.files`. The panel
checks the field's size, accepted types and upload rule. The handler decides
whether to store the bytes. File inputs and multi-step actions run in the
foreground. Mount checks the relationship targets and allowed transitions.

### Run from a related list or link

Row, bulk and standalone actions in a `has_many` panel receive
`ActionContext::parent`, which contains the parent resource, its record ID
and the child's relation key. The server checks access to the parent and
association and checks that every selected record still belongs there.
Follow-up steps keep this context and check it again.

Use `.in_association("categories", "category_id")` on a product action
to offer it only in that related list. Mount checks that the named panel
exists. Outside a related list, a regular action receives no parent.

Link to `/admin/products/action/publish?ids=1,2` to open an action's
confirmation dialog. The browser also accepts the older hash-link form
`/admin#/products/action/publish?ids=1,2`. The link only opens the dialog.
Submitting it checks the usual resource, row and action permissions.
Use an action link from a menu or dashboard. Standalone actions can also
use the existing menu and dashboard action declarations.

### When and for whom

```rust
use activeadmin::View;

CustomAction::new("publish", "Publish", publish)
    .only_when(|post| post["status"] == "draft")
    .allowed_if(|ctx, user_pid| async move { is_editor(&ctx, &user_pid).await })
    .visible_on(View::Show)
```

- **`only_when`** looks at each record as stored. A record's page leaves the
  button out where it doesn't apply, and the list does when none of the selected
  rows qualifies. Records it doesn't apply to are skipped and counted; if none
  is left, the run is refused. The record isn't locked meanwhile, so check in
  your own code whatever must hold.
- **`allowed_if`** decides who gets the button and may run it, on top of the
  permission in `requires`.
- **`visible_on`** puts the button only above the list (`View::Index`) or only
  on a record's page (`View::Show`). It isn't a permission.

### Ones that are hard to undo

```rust
CustomAction::new("purge", "Purge", purge)
    .destructive()           // a red button, and it asks before running
    .confirm_text("PURGE")   // which also has to be typed, exactly
```

Each works without the other. The dialog says how many records it will run on,
and the server refuses a run without the right text. That text guards against a
slip, not against anyone, since it's on the screen: `requires` and `allowed_if`
decide who may run it.

### The dialog

```rust
CustomAction::new("send", "Send email", send)
    .description("Customers get it at once, and it can't be taken back.")
    .confirm_label("Send now")
    .wide()
    .closes_on_backdrop()
```

`description` and `confirm_label` make the action ask before running. `wide`
suits a long form, and `closes_on_backdrop` closes it on a click outside, losing
what was typed; both need an action that opens a dialog. Translate the texts
with `resources.products.action_descriptions.send` and
`resources.products.action_confirm_labels.send`.

## Action feedback

Use `CustomAction::with_result` to send several notices in order:

```rust
Ok(ActionResult::new()
    .succeed("Orders checked")
    .info("The report is ready")
    .warn("One order needs review")
    .error("One notification could not be delivered"))
```

`.error(...)` reports an issue within a completed run. Return `Err(message)`
from the handler to report a failed run. An empty result is silent.
`.silent()` clears the result's notices and can be combined with a redirect
or download. The panel localizes the severity labels. Use `ActionContext::locale`
to choose the message text in your handler.

Notices follow redirects within the panel. The jobs panel shows the
feedback from the latest successful batch, alongside the job's progress
and failed batches. Existing actions that return a single message keep
their usual response.

## Send back a file or a page

`with_result` gets the same `ActionContext` as `with_context`, and returns an
`ActionResult` in place of the text:

```rust
use activeadmin::{ActionResult, CustomAction};

CustomAction::with_result("invoice", "Invoice", |action| async move {
    let pdf = invoice(&action.ctx.db, &action.ids).await.map_err(|e| e.to_string())?;
    Ok(ActionResult::success("Made").download("invoice.pdf", pdf))
})
```

- `.download(name, bytes)` saves a file in the user's browser. It travels in the
  reply, so it's at most 10 MiB.
- `.redirect(to)` opens a page: `/admin/orders/12` shows that record with your
  message, an `http(s)` address leaves the panel. Other kinds of address are
  refused.

The action has run either way; if what it sends back can't be used, the user is
told so and the log says why. There's nothing to ask for a reload: the list or
record is loaded again after every successful run.

## In the background

An action over many records, or a slow one, would time out while the user
waits. Queue it instead:

```rust
CustomAction::new("reindex", "Reindex", |ctx, ids| async move {
    reindex(&ctx.db, &ids).await.map_err(|e| e.to_string())?;
    Ok(format!("Reindexed {}", ids.len()))
})
.chunk(500) // or just `.in_background()`
```

The panel answers "Queued: Reindex." at once, and a box at the bottom right
shows how many records it has got through. Its **Cancel** stops it after the
batch it is on. When it ends the list is loaded again, and the box stays until
the user puts it away.

- `chunk(n)` calls `run` once per `n` records, in order, with `ids` the batch.
  Without it, all the records are one batch. It takes 1 to 10,000.
- A batch that fails, with an `Err` or a panic, is written down with its reason
  and shown in the box, and the next one goes ahead. Those records aren't in
  the history; those of the batches that went well are, as for any action.
- Up to 10,000 records may be picked for it, instead of 500. Over 500, only
  such actions are offered; bulk edit and delete are not.
- Who may run it, its `allowed_if`, `rows` and `only_when` are decided when the
  button is pressed, as for any action. Records are not checked again for each
  batch.
- It runs in the server's own process, not in a queue that outlives it: a
  restart ends the jobs that are running, and what they did stays done. Jobs
  are kept in memory for an hour after they end, and each user sees only their
  own. The panel asks the server once a second while any is running.
- What `run` hands over besides the message, a file or a page to open
  (`ActionResult`), has nobody to be handed to and is dropped.
- `mount` refuses a `chunk` of 0 or over 10,000, and one on a `standalone`
  action, which has no records to cut up. A `standalone` action may still be
  `in_background`: it is one batch.

Translate the box with the `jobs.*` keys of the locale files.

## Without a record

An import or a sync runs on no record in particular:

```rust
CustomAction::with_context("sync", "Sync", |action| async move {
    sync(&action.ctx, &action.user_pid).await.map_err(|e| e.to_string())?;
    Ok("Synced".into())
})
.standalone()
```

Its button is at the top of the list, with nothing to pick first. It takes
inputs, confirmation and `requires` (`Update` unless changed) like any action,
but not `only_when` or `visible_on`. The history is kept by record, so these
runs aren't in it, and [`rows`](permissions.md) doesn't limit what your code
touches.

## Action icons and groups

Use `.icon("📤")` on a custom action to put an emoji or a built-in icon
beside its label. Use `.action_divider()` between declarations to
separate groups.

```rust
products::resource()
    .action(publish().icon("📤"))
    .action_divider()
    .action(archive().icon("inbox"))
```

When two or more actions are available in the same place, the panel groups
them under **Actions**. A single available action has its own button.
Dividers appear between visible groups after applying permissions, view
settings and the selected rows. Each divider must separate two groups of
declared actions. A blank icon or an invalid divider fails at mount.

## Edit many at once

Say which fields may be changed on many records together:

```rust
products::resource().bulk_editable(&["status", "category_id", "price"])
```

Select rows in the list, press **Edit**, tick what to change and save. Each
record is saved as if edited by itself, so permissions, `rows`, validations,
hooks and history all apply. Records that can't take the change are listed with
the reason; the others are saved.

Fields that are read-only, `unique`, passwords, files or rich text can't be
listed. One edit covers at most 500 records.

## Delete many at once

Anyone who may delete records can select rows in the list and press **Delete**.
Each record is deleted as if by itself, so permissions, `rows`, hooks, history
and [the trash](records.md#trash) apply, and a record still in use stays. Those that
couldn't go are listed with the reason. One go covers at most 500 records.
