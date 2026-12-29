# Notification inbox

Give staff an inbox with a bell on every panel page, and send notices from your
code. You provide the table and share one `Notifications` handle with whatever
sends.

## Set up the table

Create it in a migration and use an entity like this. `DateTimeWithTimeZone` is
from SeaORM's prelude.

```rust
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "admin_notifications")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub recipient_pid: String,
    pub title: String,
    pub body: Option<String>,
    pub level: String,
    pub resource: Option<String>,
    pub record_id: Option<String>,
    pub created_at: DateTimeWithTimeZone,
    pub expires_at: DateTimeWithTimeZone,
    pub read_at: Option<DateTimeWithTimeZone>,
}

#[derive(Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
```

- Size the title and body text columns for your messages.
- The only primary key is `id`, an auto-incrementing integer or a UUID (the panel
  generates UUIDs). `mount` checks the key, columns and types.
- Index `(recipient_pid, expires_at)` for reads, and `expires_at` if your cleanup
  job needs it.

## Enable the bell and send notices

```rust
use activeadmin::{ActiveAdmin, Notification, NotificationLevel, Notifications};

let inbox = Notifications::new::<admin_notifications::Entity, admin_notifications::ActiveModel>();
let active_admin = ActiveAdmin::new("Back office")
    .authorize(authorize_staff)
    .resource(products_resource())
    .notifications(inbox.clone());

// In an action, a save hook or a job with the appropriate data context:
inbox
    .send(
        &ctx,
        recipient_pid,
        Notification::new("Stock count completed")
            .body("You can review the updated product.")
            .level(NotificationLevel::Success)
            .record("products", product_id),
    )
    .await?;
```

`send` takes the recipient's panel PID and an `activeadmin::Context`, the tenant's
in a tenant panel (actions and hooks already have it). Users read their own inbox
for the selected tenant.

A linked notice shows only while the user can read that record. The message itself
is shown as you wrote it, so don't put restricted data in it.

## Reading and expiry

The bell loads the latest page, with **Older**, **Newer** and **Mark as read**. The
badge refreshes every 30 seconds while the tab is visible, and shows `99+` above
99.

Notices expire after 30 days, or at `.expires_at(time)`, and then leave the inbox
and count. To delete the rows, run `inbox.purge_expired(&ctx).await?` in a job,
with each tenant's context.
