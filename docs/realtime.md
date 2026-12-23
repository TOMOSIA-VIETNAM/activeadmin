# Realtime updates

Open pages hear of changes made elsewhere, without reloading:

```rust
ActiveAdmin::new("Admin").realtime()
```

- A list says **Updates available**, with a **Refresh** button. Rows don't move
  until it is pressed. A list with [`refresh_every`](lists.md#automatic-refresh)
  keeps refreshing on its own as before; the message goes once it has.
- A record page offers **Refresh** the same way.
- The Edit form warns as soon as someone else saves the record, with the same
  choices as [an edit conflict](forms.md#edit-conflicts): load their version or save yours.
  Nothing typed is touched, and [autosave](forms.md#autosave) pauses until the
  choice is made. It also says when the record is no longer available.

A user's own changes aren't announced to them, in any of their tabs. While
[signed in as someone else](permissions.md#signing-in-as-someone-else), the
changes are the administrator's: that user is told of them, the administrator
isn't.

## Who hears what

An event names a resource and record ids, never values or who made the change.
Before sending it, the panel asks again who is listening, and checks
[`authorize`](permissions.md), [`rows`](permissions.md#rows-per-user), the
tenant, and `authorize_record` with `Action::Read`. A record that leaves a
user's rows or is deleted is told the same way, and only to a user who had it
on screen, or was told of it, while they could see it.

A list is told of any record of its resource that its user may see, new or
changed, whether or not it matches the search and filters of the list. A page
that subscribes a moment after loading is told what changed in between. Records
are named as addresses name them, so [hidden
ids](permissions.md#hidden-record-ids) stay hidden.

The stream ends when the user signs out, their token expires or they lose
access. An open stream is checked every 30 seconds, and before anything is
sent:

```rust
use activeadmin::Realtime;

ActiveAdmin::new("Admin").realtime_with(
    Realtime::new()
        .recheck_every(Duration::from_secs(10))
        .streams_per_user(8),
)
```

## Changes your own code makes

The panel, the REST API, bulk changes, reordering, the tree, CSV import and
custom actions on picked records announce what they change. Writes of your own
(a background job, a controller, an action that changes other records) don't
pass through them. Keep a `Realtime` and say so:

```rust
static REALTIME: LazyLock<Realtime> = LazyLock::new(Realtime::new);

ActiveAdmin::new("Admin").realtime_with(REALTIME.clone())

// After writing the row:
REALTIME.changed("orders", order.id);
// In a panel with tenants:
REALTIME.changed_in("north", "orders", order.id);
```

Resources on the same table hear of each other's changes.

Each panel of an app has its own events. Give several panels clones of one
`Realtime` to have them hear of each other's changes; they match resources by
name.

## Several server processes

Events stay within one process. To carry them to the others, such as more web
servers or a separate job worker, pass them through Redis, Postgres
`LISTEN`/`NOTIFY` or anything else that delivers text:

```rust
let realtime = Realtime::new().relay(move |message| {
    // Called while a save waits, so only hand it to a task that publishes it.
    let _ = outbox.send(message);
});
// Where that channel is read, in every process:
realtime.receive(&message);
```

A process ignores its own messages when they come back to it. Messages hold
the tenant, the record id and the `pid` of who changed it, so keep the channel
private.

## Connections, proxies and shutdown

Each tab holds one stream: a `POST` to `/admin/api/realtime` answered with
server-sent events, signed in like any other request.

- A tab hidden for a minute lets its stream go, and says there may be updates
  when it is back. HTTP/1.1 allows a browser six connections to a host across
  all tabs, so there it lets go after 5 seconds. Serve the panel over HTTP/2
  if people keep many windows open.
- A user may have 5 streams at once in a process; another one ends the oldest
  until its tab is used again.
- A comment is sent every 15 seconds to keep proxies from closing the stream,
  and `X-Accel-Buffering: no` asks nginx not to hold it back. Turn response
  buffering off for this path in other proxies, and give their read timeout
  more than 15 seconds.
- Open streams would keep a graceful shutdown waiting. `ActiveAdmin::mount`, in
  a Loco app, ends them when the server is told to stop. With
  `ActiveAdmin::mount_with`, keep a `Realtime` and call `close` on it from your
  shutdown signal.
