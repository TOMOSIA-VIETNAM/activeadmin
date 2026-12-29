# Realtime updates

Show changes other people make, without reloading:

```rust
ActiveAdmin::new("Admin").realtime()
```

- **List:** shows **Updates available** with a **Refresh** button. Rows don't move
  until you press it. A list with
  [`refresh_every`](lists.md#automatic-refresh) keeps refreshing as before, and
  the message goes once it has.
- **Record page:** offers **Refresh** the same way.
- **Edit form:** warns as soon as someone else saves, with the choices of
  [an edit conflict](forms.md#edit-conflicts). What you typed is untouched, and
  [autosave](forms.md#autosave) pauses until you choose. It also says when the
  record is gone.

You aren't told of your own changes, in any tab. While
[signed in as someone else](permissions.md#signing-in-as-someone-else), changes
are the administrator's: that user is told, the administrator isn't.

## Who hears what

Events carry a resource and record ids, never values or who made the change.
Before sending, the panel rechecks each listener:
[`authorize`](permissions.md), [`rows`](permissions.md#rows-per-user), tenant and
`authorize_record` with `Action::Read`.

- A record that leaves your rows or is deleted is only told to you if you had it
  on screen, or heard of it, while you could see it.
- A list hears of any record of its resource you may see, whether or not it matches
  its search and filters.
- A page that subscribes just after loading gets what changed in between.
- [Hidden ids](permissions.md#hidden-record-ids) stay hidden.

The stream ends on sign-out, token expiry or lost access. Open streams are checked
every 30 seconds and before anything is sent. To change that and the limit per
user:

```rust
use activeadmin::Realtime;

ActiveAdmin::new("Admin").realtime_with(
    Realtime::new()
        .recheck_every(Duration::from_secs(10))
        .streams_per_user(8),
)
```

## Changes your own code makes

The panel, REST API, bulk changes, reordering, tree, CSV import and custom actions
on picked records announce their changes. Your own writes (a job, a controller, an
action changing other records) don't. Keep a `Realtime` and tell it:

```rust
static REALTIME: LazyLock<Realtime> = LazyLock::new(Realtime::new);

ActiveAdmin::new("Admin").realtime_with(REALTIME.clone())

// After writing the row:
REALTIME.changed("orders", i64::from(order.id));
// In a panel with tenants:
REALTIME.changed_in("north", "orders", i64::from(order.id));
```

Resources on one table hear of each other's changes. Panels keep their own events;
give them clones of one `Realtime` to share them, matched by resource name.

## Several server processes

Events stay inside one process. To reach others, such as more web servers or a job
worker, pass them through Redis, Postgres `LISTEN`/`NOTIFY` or anything that
delivers text:

```rust
let realtime = Realtime::new().relay(move |message| {
    // Called while a save waits, so only hand it to a task that publishes it.
    let _ = outbox.send(message);
});
// Where that channel is read, in every process:
realtime.receive(&message);
```

A process ignores its own messages when they return. Messages hold the tenant,
record id and the `pid` of who changed it, so keep the channel private.

## Connections, proxies and shutdown

Each tab holds one stream: a `POST` to `/admin/api/realtime` answered with
server-sent events, signed in like any request.

- A tab hidden for a minute drops its stream and says there may be updates when it
  returns. HTTP/1.1 allows six connections per host across tabs, so there it drops
  after 5 seconds. Use HTTP/2 if people keep many windows open.
- A user has up to 5 streams per process; another ends the oldest until its tab is
  used again.
- **Proxies:** a comment is sent every 15 seconds and `X-Accel-Buffering: no` asks
  nginx not to buffer. Turn buffering off for this path elsewhere, with a read
  timeout over 15 seconds.
- **Shutdown:** open streams would hold up a graceful shutdown. `ActiveAdmin::mount`
  ends them when a Loco server stops. With `mount_with`, keep a `Realtime` and call
  `close` on it from your shutdown signal.
