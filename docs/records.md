# Hooks, trash and history

## Hooks

Run your own code around saving and deleting. Every hook knows who is signed
in.

```rust
use stationmaster::Resource;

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

## History

See who changed what, and when:

```sh
cargo stationmaster history   # with your database running
```

That creates an `admin_changes` table and adds it to your panel:

```rust
Station::new("My App")
    .history::<admin_changes::Entity, admin_changes::ActiveModel>()
    .user_name(user_name) // async fn(AppContext, user_pid: String) -> Option<String>
```

Each record's page then lists its last 50 events: created, edited (with the old
and new values), or an action run on it. A password is only noted as changed.
Only what's done through the panel is recorded, and deleting a record keeps its
rows in the table, though there's no page left to show them.

Records with UUID ids need `subject_id` to be a string column. The command makes
it one; a table made by an earlier version has a number there, so change its
type first.
