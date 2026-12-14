# Permissions

`Station::authorize` decides who gets into the panel. To limit what they can do
with one resource, give it a rule:

```rust
use stationmaster::Action;

// Everyone may look, only owners may change things.
products::resource().authorize(|ctx, user_pid, action| async move {
    action == Action::Read || is_owner(&ctx, &user_pid).await
})
```

The actions are `Read`, `Create`, `Update` and `Delete`. A resource without a
rule allows all of them. Without `Read`, a resource is invisible: it leaves the
menu, other resources stop showing its names, and writing to it is refused too.

### Per record

When the answer depends on what the record holds, look at it:

```rust
orders::resource().authorize_record(|_ctx, _user_pid, action, order| async move {
    // Paid orders stay.
    action != Action::Delete || order["status"] != "paid"
})
```

It's asked before a record is edited (`Update`) or deleted (`Delete`), and
before a custom action runs on it (with what the action requires). The resource
rule above must allow it too.

The record stays visible; its buttons that wouldn't work are left out, and the
API refuses with status 403. An action run on many records skips the ones it may
not touch and says how many. To hide records altogether, use `rows`, below.

Lists ask about every row they show, so keep the rule quick.

## Rows per user

Permissions say what someone may do with a resource. `rows` says **which
records**: one shop's orders, or an author's own posts.

```rust
use sea_orm::{ColumnTrait, Condition};
use stationmaster::Rows;

orders::resource().rows(|ctx, user_pid| async move {
    match shop_of(&ctx, &user_pid).await {
        Some(shop) => Condition::all().add(orders::Column::ShopId.eq(shop)).into(),
        None => Rows::None,
    }
})
```

Return a condition, `Rows::All` or `Rows::None`. Rows outside it don't exist as
far as that user can tell:

- They're left out of lists, search, exports, dropdowns and `has_many` lists,
  and opening, editing, deleting or acting on one answers "not found".
- A record can't be created or edited so that it ends up outside.
- A record that already points at one keeps doing so when saved, without its
  name being shown.

Your own queries aren't limited: dashboard cards, and whatever a custom action
looks up besides the records it was given. Nor are
[pictures](files-and-rich-text.md#pictures) in rich text, which anyone with the address can see.

## Fields per user

Hide a field from some users, or let them see it without changing it:

```rust
use loco_rs::app::AppContext;
use stationmaster::Field;

async fn manager(ctx: AppContext, user_pid: String) -> bool {
    is_manager(&ctx, &user_pid).await
}

// only managers know the cost
Field::number("cost").visible_if(manager)
// everyone sees the price, only managers change it
Field::number("price").editable_if(manager)
```

To anyone else a hidden field doesn't exist: it's left off every page, export
and history entry, can't be searched, sorted or filtered by, and is ignored if
sent. A field they may not edit is like a `readonly` one.

When such a user creates a record, a column that can't be empty needs a default
from the database or from [`before_save`](records.md#hooks).

## What a user sees

A record that doesn't exist, or that's outside `rows`, shows a "not found" page,
and so does a resource the user may not read, so neither gives away what's
there. Opening a form without the permission to save it says so at once. The
server checks every request whatever the pages show.
