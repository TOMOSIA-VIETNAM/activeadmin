# Notification inbox

Add a persistent inbox with a bell on authenticated panel pages. The host
provides the SeaORM table and shares the same `Notifications` handle with
the code that sends notifications.

## Set up the table

Create the table in an app migration and use an entity with these columns.
`DateTimeWithTimeZone` is the SeaORM prelude type. An index on
`(recipient_pid, expires_at)` supports reads and expiry checks. Index
`expires_at` separately if the cleanup job needs it.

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

Store the title and body as text columns sized for your app's messages.
Use an auto-incrementing integer or a UUID for the sole primary key, named
`id`. ActiveAdmin generates UUIDs on delivery and validates the model's key,
required columns and types at mount.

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

Pass the panel user's PID and an `activeadmin::Context`. In a tenant panel, use
the recipient's tenant context. Actions and hooks already receive the context
for their tenant. The browser reads the inbox belonging to the signed-in user
and selected tenant. A linked notice appears only while the user can read that
live record under the current resource and row rules. The inbox shows the
message supplied by the app. Use recipient-appropriate text if it mentions
record data or fields that may have restricted visibility.

Opening the bell loads the latest page. Use **Older** and **Newer** to browse
and **Mark as read** to clear an unread notice. The badge refreshes every 30
seconds while the browser tab is visible and shows `99+` above 99.

Notices expire 30 days after delivery by default. Set `.expires_at(time)` to
override the deadline. Expired notices disappear from the inbox and unread
count. Schedule `inbox.purge_expired(&ctx).await?` in an app job to remove
expired rows, using each tenant's context in a tenant panel.
