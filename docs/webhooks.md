# Webhooks

Tell another system when a record is created, changed or deleted. The panel sends
a signed `POST` for each change, in the background, retries it when it fails and
logs it. Webhooks need Loco (the default `loco` feature) and `ActiveAdmin::mount`.

```sh
cargo activeadmin webhooks   # with your database running
```

That creates the `admin_webhook_deliveries` table and adds it to your panel.
Then declare where to send:

```rust
use activeadmin::{Event, Webhook};

ActiveAdmin::new("Admin")
    .webhook_deliveries::<admin_webhook_deliveries::Entity, admin_webhook_deliveries::ActiveModel>()
    .webhook(
        Webhook::new("https://example.com/hooks/admin")
            .on([Event::Created, Event::Updated, Event::Deleted])
            .secret(std::env::var("WEBHOOK_SECRET").unwrap_or_default()),
    )
    .webhook_log(|ctx, pid| async move { is_admin(ctx, pid).await })
```

- The secret is at least 24 random bytes in base64, with or without the `whsec_`
  prefix; `openssl rand -base64 32` makes one.
- Declare `webhook` again for another URL.
- A webhook hears of every resource; [change what is sent](#changing-what-is-sent)
  to narrow that.

`mount` refuses a URL that isn't `http` or `https` or holds a user name or
password, no events or one named twice, a missing or unusable secret, the same URL
twice, and webhooks without the delivery table.

## What is sent

```json
{
  "type": "products.updated",
  "timestamp": "2026-03-01T09:30:00Z",
  "resource": "products",
  "id": 42,
  "action": "update",
  "data": { "id": 42, "name": "Mouse", "price": 2 }
}
```

A [panel with tenants](permissions.md) adds `tenant`. `action` says more than
`type`: `create`, `update`, `delete`, `force_delete` or `restore`.

`data` is the stored record (for a deletion, as it was), with its `id` and the
**declared** fields that everyone who may see the record sees. It never holds:

- undeclared columns;
- `password` and `hidden` fields;
- fields a [role](permissions.md) hides, once that role has applied to a request
  since the app started;
- fields with `visible_if`, fields in a panel or tab with `visible_if`, and other
  fields showing the same column;
- file fields with rules on who may do what with them, inside repeaters and blocks
  too;
- fields hidden from both list and record page (form only), and other fields
  showing the same column;
- fields whose `show_when`, or panel's or tab's `visible_when`, doesn't hold for
  the record;
- values that aren't the record's own columns: computed, aggregate, array and
  preview fields, record links, unsaved inputs and `through` fields.

A file field holds the stored path, not the file. Many-to-many ids are sent for
created and updated records, not deletions. The server sends webhooks, not a user,
so [row rules](permissions.md) don't narrow them: every change to a declared
resource is sent.

### Changing what is sent

`payload` gets the event and the body above, and returns what to send, or `None`
to send nothing:

```rust
Webhook::new(url)
    .on([Event::Updated])
    .secret(secret)
    .payload(|_event, body| (body["resource"] == "products").then_some(body))
```

The body holds nothing beyond the list above; what you add is up to you. It runs
while the user waits for the save, so keep it quick.

## Which changes are sent

A webhook hears of a change once it is committed.

| What happens | Event |
|---|---|
| Create: form, quick create, duplicate, CSV import, REST API, nested rows | `Created` |
| Edit: form, inline, bulk edit, Kanban card, calendar, REST API, nested rows | `Updated` |
| Manual ordering | `Updated` for each record that moved |
| Attaching or detaching, a many-to-many table | `Updated` for the record changed |
| A `through` field | `Updated` for the record that holds the column |
| Undoing an edit, going back to a version, publishing and unpublishing | `Updated` |
| Delete, to the trash or for good, also in bulk | `Deleted` |
| Restore from the trash | `Updated`, `action` `restore` |
| Undo on an [undoable delete](records.md#undo-a-delete) | nothing: the delete was never sent |
| A `destroy_with` that keeps the record | `Updated` |
| Saving with nothing changed | nothing |

Changes the panel doesn't make are not sent: your own code, including what a
[custom action](actions.md) writes, database cascades, and the links removed
from other records when one is deleted.

## Verifying a request

Requests follow [Standard Webhooks](https://www.standardwebhooks.com), so its
libraries verify them in most languages:

| Header | What it holds |
|---|---|
| `webhook-id` | The delivery, the same on every retry: skip one you have handled. |
| `webhook-timestamp` | When this attempt was sent, in Unix seconds. |
| `webhook-signature` | `v1,` and the base64 HMAC-SHA256 of `{id}.{timestamp}.{body}`. |

The key is the secret's bytes (base64 decoded, after `whsec_`). Sign the body
exactly as received, compare in constant time, and refuse timestamps more than a
few minutes old. In Rust, with the `standardwebhooks` crate:

```rust
standardwebhooks::Webhook::new(&secret)?.verify(&body, &headers)?;
```

Requests may arrive out of order; `timestamp` says when the change happened.

## Delivery and retries

A `2xx` answer within 15 seconds counts as delivered. Anything else is retried 8
more times, after 30 seconds and then twice as long each time, up to an hour
(about two hours in all). `410 Gone` ends it at once, and redirects aren't
followed. Change retries with `.webhook_retries(5, Duration::from_secs(10))`. A
slow or dead receiver never delays or fails the save. A process sends at most four
requests to one URL at a time.

Where deliveries wait depends on your Loco `workers.mode`:

- **`BackgroundQueue`**: each is a job of a Loco worker. Register it, or the
  jobs stay queued:

  ```rust
  async fn connect_workers(ctx: &AppContext, queue: &Queue) -> Result<()> {
      use activeadmin::Mount;
      crate::admin::active_admin()
          .connect_webhooks(ctx, queue)
          .await
  }
  ```

  With a Postgres or SQLite queue, Loco schedules each retry and jobs outlive a
  restart. Redis queues don't retry, so there the job makes the first attempt
  and the worker process the retries: a restart drops those still waiting.

- **Other modes**: tasks of the server process send them, and a restart drops
  those still waiting.

## Delivery log

Every attempt is a row in `admin_webhook_deliveries`, with the URL's scheme, host
and port (path shown as `/…`, query left out) and the first 1,000 characters of
the answer. The request body isn't kept. The panel never deletes rows, so prune
old ones as you like.

`webhook_log` adds a **Webhook deliveries** page for the users its check allows,
given their `pid`, and nobody without it. Each sees only attempts about records
they may read.

A token in the path or query is neither written nor shown, but one in the host
name is. Rows from an earlier version keep the whole path: prune them, and replace
any secret that was in one.
