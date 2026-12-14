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
