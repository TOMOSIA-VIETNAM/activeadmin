//! Telling open panels that records changed. An event says which record of
//! which resource changed, never what it holds: each stream asks, as its own
//! user, whether that record may be told of.
//!
//! Like `write`, nothing in here knows about HTTP.

use std::{
    collections::{HashSet, VecDeque},
    future::Future,
    panic::{catch_unwind, AssertUnwindSafe},
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tokio::sync::Notify;

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;
use crate::Id;

/// The most changed records a stream holds before it is told to refresh.
const MOST_PENDING: usize = 1000;
/// The changes kept for a stream that opens a moment after they were made.
const MOST_RECENT: usize = 1000;

type Relay = dyn Fn(String) + Send + Sync;

/// Where changes to records are announced, and heard by the panels that are
/// open. [`ActiveAdmin::realtime`](crate::ActiveAdmin::realtime) makes one of its own.
/// Make one yourself, and give a clone to
/// [`ActiveAdmin::realtime_with`](crate::ActiveAdmin::realtime_with), to announce what
/// your own code changes, or to run several server processes.
///
/// ```ignore
/// static REALTIME: LazyLock<Realtime> = LazyLock::new(Realtime::new);
///
/// ActiveAdmin::new("Shop").realtime_with(REALTIME.clone())
///
/// // In a background job, after writing the row:
/// REALTIME.changed("orders", order.id);
/// ```
#[derive(Clone)]
#[must_use]
pub struct Realtime {
    hub: Arc<Hub>,
    relay: Option<Arc<Relay>>,
    pub(crate) streams_per_user: usize,
    pub(crate) recheck: Duration,
}

struct Hub {
    /// Tells this hub's own messages apart when a relay echoes them.
    instance: String,
    open: Mutex<Open>,
    closed: AtomicBool,
    /// Ends the streams when it is done: the server stopping.
    stop: Mutex<Option<Stop>>,
}

type Stop = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Who is listening, and what was said lately.
#[derive(Default)]
struct Open {
    listeners: Vec<Arc<Listener>>,
    recent: VecDeque<(Instant, Message)>,
    /// When the newest change no longer kept was made.
    forgot: Option<Instant>,
}

/// What one process tells the others.
#[derive(Clone, Deserialize, Serialize)]
struct Message {
    from: String,
    tenant: Option<String>,
    resource: String,
    id: Id,
    /// Whose change it is, if a user made it in the panel or over the API.
    by: Option<String>,
}

/// One open stream, as the hub knows it.
pub(crate) struct Listener {
    tenant: Option<String>,
    pid: String,
    resources: HashSet<String>,
    pending: Mutex<Pending>,
    notify: Notify,
}

/// Why a stream is to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// The user opened more streams than are kept, and this was the oldest.
    Replaced,
    /// The app is shutting the hub down.
    Closed,
}

/// What a stream has still to deal with.
#[derive(Default)]
pub(crate) struct Pending {
    pub changes: HashSet<(String, Id)>,
    /// Too much happened to keep: the reader is to load afresh.
    pub overflowed: bool,
    pub end: Option<End>,
}

/// A stream's place in the hub, given up when it is dropped.
pub(crate) struct Subscription {
    hub: Arc<Hub>,
    listener: Arc<Listener>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for Realtime {
    fn default() -> Self {
        Self::new()
    }
}

impl Realtime {
    pub fn new() -> Self {
        Self {
            hub: Arc::new(Hub {
                instance: uuid::Uuid::new_v4().to_string(),
                open: Mutex::default(),
                closed: AtomicBool::new(false),
                stop: Mutex::default(),
            }),
            relay: None,
            streams_per_user: 5,
            recheck: Duration::from_secs(30),
        }
    }

    /// Carry changes to the app's other server processes, through Redis or
    /// Postgres for instance. `send` gets each change made in this process, as
    /// text to give to [`receive`](Realtime::receive) in the others. It runs
    /// while the user waits for the save, so hand the sending to a task.
    ///
    /// ```ignore
    /// Realtime::new().relay(move |message| {
    ///     let _ = to_redis.send(message);
    /// })
    /// ```
    pub fn relay(mut self, send: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.relay = Some(Arc::new(send));
        self
    }

    /// The most streams one user may have open in this process, 5 unless said
    /// otherwise. Opening another ends the oldest.
    pub fn streams_per_user(mut self, streams: usize) -> Self {
        self.streams_per_user = streams;
        self
    }

    /// How often an open stream asks again who its user is and what they may
    /// see, when nothing changes: 30 seconds unless said otherwise. It is asked
    /// before anything is told, whatever this says.
    pub fn recheck_every(mut self, interval: Duration) -> Self {
        self.recheck = interval;
        self
    }

    /// Announce that your own code created, changed or deleted record `id` of
    /// the resource called `resource`. What the panel and the REST API change
    /// is announced already. Give a string id with [`Id::text`]. In a panel
    /// with tenants, use [`changed_in`](Realtime::changed_in).
    pub fn changed(&self, resource: &str, id: impl Into<Id>) {
        self.publish(None, resource, id.into(), None);
    }

    /// The same, for a record of the tenant with key `tenant`.
    pub fn changed_in(&self, tenant: &str, resource: &str, id: impl Into<Id>) {
        self.publish(Some(tenant), resource, id.into(), None);
    }

    /// Take a message another process [sent](Realtime::relay). One of this
    /// hub's own, or one that can't be read, is left alone.
    pub fn receive(&self, message: &str) {
        match serde_json::from_str::<Message>(message) {
            Ok(message) if message.from != self.hub.instance => self.hub.deliver(&message),
            Ok(_) => {}
            Err(error) => {
                tracing::warn!(target: "loco_rs::station", %error, "couldn't read a realtime message");
            }
        }
    }

    /// End every open stream, so that the server can shut down without waiting
    /// for them. `ActiveAdmin::mount` does this itself in a Loco app; with
    /// `ActiveAdmin::mount_with`, call it from your shutdown signal.
    pub fn close(&self) {
        self.hub.closed.store(true, Ordering::SeqCst);
        for listener in locked(&self.hub.open).listeners.drain(..) {
            listener.end(End::Closed);
        }
    }

    /// Close when `stop` is done. It is only waited for once a stream opens,
    /// so that nothing listens for signals in a process that serves none.
    #[cfg_attr(not(feature = "loco"), allow(dead_code))]
    pub(crate) fn close_on(&self, stop: impl Future<Output = ()> + Send + 'static) {
        *locked(&self.hub.stop) = Some(Box::pin(stop));
    }

    pub(crate) fn publish(&self, tenant: Option<&str>, resource: &str, id: Id, by: Option<&str>) {
        let message = Message {
            from: self.hub.instance.clone(),
            tenant: tenant.map(str::to_string),
            resource: resource.to_string(),
            id,
            by: by.map(str::to_string),
        };
        self.hub.deliver(&message);
        let Some(relay) = &self.relay else { return };
        match serde_json::to_string(&message) {
            // The change is saved: the app's code must not fail the request.
            Ok(text) => {
                if catch_unwind(AssertUnwindSafe(|| relay(text))).is_err() {
                    tracing::error!(target: "loco_rs::station", "the realtime `relay` panicked");
                }
            }
            Err(error) => {
                tracing::error!(target: "loco_rs::station", %error, "couldn't write a realtime message");
            }
        }
    }

    /// Hear of changes to `resources` in `tenant` that `pid` didn't make,
    /// those of the last `since` included.
    pub(crate) fn subscribe(
        &self,
        tenant: Option<&str>,
        pid: &str,
        resources: HashSet<String>,
        since: Option<Duration>,
    ) -> Subscription {
        if let Some(stop) = locked(&self.hub.stop).take() {
            let realtime = self.clone();
            tokio::spawn(async move {
                stop.await;
                realtime.close();
            });
        }
        let listener = Arc::new(Listener {
            tenant: tenant.map(str::to_string),
            pid: pid.to_string(),
            resources,
            pending: Mutex::default(),
            notify: Notify::new(),
        });
        let mut open = locked(&self.hub.open);
        if self.hub.closed.load(Ordering::SeqCst) {
            listener.end(End::Closed);
        } else {
            let theirs = |other: &Arc<Listener>| {
                other.pid == listener.pid && other.tenant == listener.tenant
            };
            let listeners = &mut open.listeners;
            let held = listeners.iter().filter(|other| theirs(other)).count();
            // They are kept in the order they came, so the first is the oldest.
            for _ in self.streams_per_user..=held {
                if let Some(at) = listeners.iter().position(theirs) {
                    listeners.remove(at).end(End::Replaced);
                }
            }
            listeners.push(listener.clone());
            if let Some(since) = since.and_then(|ago| Instant::now().checked_sub(ago)) {
                if open.forgot.is_some_and(|at| at >= since) {
                    locked(&listener.pending).overflowed = true;
                    listener.notify.notify_one();
                } else {
                    for (_, message) in open.recent.iter().filter(|(at, _)| *at >= since) {
                        listener.offer(message);
                    }
                }
            }
        }
        drop(open);
        Subscription {
            hub: self.hub.clone(),
            listener,
        }
    }
}

impl Hub {
    fn deliver(&self, message: &Message) {
        let mut open = locked(&self.open);
        open.recent.push_back((Instant::now(), message.clone()));
        if open.recent.len() > MOST_RECENT {
            open.forgot = open.recent.pop_front().map(|(at, _)| at);
        }
        for listener in &open.listeners {
            listener.offer(message);
        }
    }
}

impl Listener {
    /// Keep `message` for this stream, if it is one it is to hear of.
    fn offer(&self, message: &Message) {
        if self.tenant != message.tenant
            || !self.resources.contains(&message.resource)
            || message.by.as_ref() == Some(&self.pid)
        {
            return;
        }
        let mut pending = locked(&self.pending);
        if pending.overflowed {
            return;
        }
        pending
            .changes
            .insert((message.resource.clone(), message.id));
        if pending.changes.len() > MOST_PENDING {
            pending.changes = HashSet::new();
            pending.overflowed = true;
        }
        drop(pending);
        self.notify.notify_one();
    }

    fn end(&self, end: End) {
        locked(&self.pending).end = Some(end);
        self.notify.notify_one();
    }
}

impl Subscription {
    /// Wait until there is something to [`take`](Subscription::take). It may
    /// come back with nothing.
    pub(crate) async fn wait(&self) {
        self.listener.notify.notified().await;
    }

    pub(crate) fn take(&self) -> Pending {
        std::mem::take(&mut *locked(&self.listener.pending))
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let mut open = locked(&self.hub.open);
        open.listeners
            .retain(|other| !Arc::ptr_eq(other, &self.listener));
    }
}

impl ActiveAdmin {
    pub(crate) fn check_realtime(&self) -> Result<()> {
        let Some(realtime) = &self.realtime else {
            return Ok(());
        };
        let day = std::time::Duration::from_secs(24 * 60 * 60);
        let wrong = if realtime.streams_per_user == 0 {
            "`streams_per_user` must be at least 1"
        } else if realtime.recheck.is_zero() || realtime.recheck > day {
            "`recheck_every` must be more than zero and at most a day"
        } else {
            return Ok(());
        };
        Err(Error::Message(format!("activeadmin: `realtime`: {wrong}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watching(realtime: &Realtime, pid: &str) -> Subscription {
        since(realtime, pid, None)
    }

    fn since(realtime: &Realtime, pid: &str, ago: Option<Duration>) -> Subscription {
        realtime.subscribe(None, pid, HashSet::from(["products".to_string()]), ago)
    }

    #[test]
    fn a_stream_that_opens_late_hears_what_it_missed_or_is_told_to_refresh() {
        let realtime = Realtime::new();
        realtime.changed("products", 1);
        let minute = Some(Duration::from_secs(60));
        assert_eq!(since(&realtime, "ann", minute).take().changes.len(), 1);
        assert!(since(&realtime, "ann", None).take().changes.is_empty());
        for id in 0..=MOST_RECENT as i64 {
            realtime.changed("products", id);
        }
        assert!(since(&realtime, "ann", minute).take().overflowed);
    }

    #[test]
    fn a_slow_reader_is_told_to_refresh_rather_than_kept_for() {
        let realtime = Realtime::new();
        let slow = watching(&realtime, "ann");
        for id in 0..=MOST_PENDING as i64 + 10 {
            realtime.changed("products", id);
        }
        let pending = slow.take();
        assert!(pending.overflowed);
        assert!(pending.changes.is_empty());
        realtime.changed("products", 1);
        assert_eq!(slow.take().changes.len(), 1);
    }

    #[test]
    fn only_so_many_streams_are_kept_for_a_user() {
        let realtime = Realtime::new().streams_per_user(2);
        let first = watching(&realtime, "ann");
        let other = watching(&realtime, "bob");
        let second = watching(&realtime, "ann");
        let third = watching(&realtime, "ann");
        assert_eq!(first.take().end, Some(End::Replaced));
        assert_eq!(second.take().end, None);
        assert_eq!(third.take().end, None);
        assert_eq!(other.take().end, None);
        drop((first, second, third));
        assert_eq!(locked(&realtime.hub.open).listeners.len(), 1);
        realtime.close();
        assert_eq!(other.take().end, Some(End::Closed));
        assert_eq!(watching(&realtime, "cy").take().end, Some(End::Closed));
    }

    #[test]
    fn a_relay_carries_changes_to_another_process_once() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let kept = sent.clone();
        let here = Realtime::new().relay(move |message| locked(&kept).push(message));
        let there = Realtime::new();
        let (near, far) = (watching(&here, "ann"), watching(&there, "ann"));
        here.changed("products", 3);
        assert_eq!(near.take().changes.len(), 1);
        for message in locked(&sent).iter() {
            here.receive(message);
            there.receive(message);
        }
        there.receive("not a message");
        assert!(near.take().changes.is_empty());
        assert_eq!(
            far.take().changes,
            HashSet::from([("products".to_string(), Id::Int(3))])
        );
    }
}
