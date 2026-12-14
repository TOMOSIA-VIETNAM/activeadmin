# Actions and bulk changes

## Actions

Buttons that run your own code on the records picked in the list, or on the one
being viewed:

```rust
use stationmaster::CustomAction;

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
`id.as_uuid()`.

The returned text is shown to the user, as success for `Ok` and as an error for
`Err`. Running an action needs the `Update` permission; change that with
`.requires(Action::Delete)`. Translate its label with
`resources.products.actions.publish`.

### When and for whom

```rust
use stationmaster::View;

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

## Send back a file or a page

`with_result` gets the same `ActionContext` as `with_context`, and returns an
`ActionResult` in place of the text:

```rust
use stationmaster::{ActionResult, CustomAction};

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
