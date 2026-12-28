# Webhooks

Tell another system when a record is created, changed or deleted: a signed
`POST` for each, sent in the background, tried again when it fails and written
down. Webhooks need Loco (the default `loco` feature) and `ActiveAdmin::mount`.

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

The secret is at least 24 random bytes in base64, with or without the
`whsec_` prefix; `openssl rand -base64 32` makes one. Declare `webhook` more
than once to tell several URLs. A webhook hears of every resource; see
[changing what is sent](#changing-what-is-sent) to narrow that.

`mount` refuses a URL that isn't `http` or `https` or that holds a user name or
password, no events or one named twice, a missing or unusable secret, the same
URL twice, and webhooks without the delivery table.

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

`tenant` is there too in a [panel with tenants](permissions.md). `action` says
more than `type`: `create`, `update`, `delete`, `force_delete` or `restore`.

`data` is the record as stored (for a deletion, as it was), holding its `id`
and the resource's **declared** fields that everybody who may see the record
sees. Never in it:

- columns you haven't declared;
- `password` and `hidden` fields;
- fields with `visible_if`, fields in a panel or tab with `visible_if`, and
  other fields showing the same column;
- file fields with rules about who may do what with them, also inside the items
  of a repeater or blocks;
- fields hidden from both the list and the record page (form only), and other
  fields showing the same column;
- fields whose `show_when`, or whose panel's or tab's `visible_when`, does not
  hold for the record;
- values that aren't the record's own columns: computed, aggregate, array and
  preview fields, record links, inputs that aren't saved and `through` fields.

A file field holds its stored path, not the file. Many-to-many ids are sent for
a created or updated record, and left out of a deletion. Webhooks are told by
the server, not by a user, so [row rules](permissions.md) don't narrow them:
every change to a declared resource is sent.

### Changing what is sent

`payload` is given the event and the body above, and returns what to send, or
`None` to send nothing:

```rust
Webhook::new(url)
    .on([Event::Updated])
    .secret(secret)
    .payload(|_event, body| (body["resource"] == "products").then_some(body))
```

What it is given holds no more than listed above; what you add to it is up to
you. It runs while the user waits for the save, so keep it quick.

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

Requests are signed as [Standard Webhooks](https://www.standardwebhooks.com)
says, so its libraries verify them in most languages. The headers are:

| Header | What it holds |
|---|---|
| `webhook-id` | The delivery, the same on every retry: skip one you have handled. |
| `webhook-timestamp` | When this attempt was sent, in Unix seconds. |
| `webhook-signature` | `v1,` and the base64 HMAC-SHA256 of `{id}.{timestamp}.{body}`. |

The key is the secret's bytes (base64 decoded, after `whsec_`). Sign the body
exactly as received, compare in constant time, and refuse a timestamp more than
a few minutes old. In Rust, with the `standardwebhooks` crate:

```rust
standardwebhooks::Webhook::new(&secret)?.verify(&body, &headers)?;
```

Requests may arrive out of order; `timestamp` says when the change happened.

## Delivery and retries

A `2xx` answer within 15 seconds is a delivery. Anything else is tried again,
8 more times, after 30 seconds and then twice as long each time, up to an hour
(about two hours in all). `410 Gone` ends it at once. Redirects are not
followed. Change the retries with `.webhook_retries(5, Duration::from_secs(10))`.
A slow or dead receiver never delays or fails the save.

Where the deliveries wait depends on the app's Loco `workers.mode`:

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

- **Other modes**: they are sent by tasks of the server process, and a restart
  drops those still waiting.

A process sends at most four requests to one URL at a time.

## Delivery log

Every attempt is a row of `admin_webhook_deliveries`, with the URL's scheme,
host and port (its path shown as `/…`, its query left out) and the first 1,000
characters of the answer. The request body is not
kept. The panel never deletes rows; prune old ones as suits you.

`webhook_log` adds a **Webhook deliveries** page. It is shown to the users its
check allows, given their `pid`, and to nobody without it. Each of them sees
only attempts about records they may read. A token in the path or the query is
neither written down nor shown; one in the host name is. Rows written by an
earlier version keep the whole path: prune them, and replace any secret that was
in one.
