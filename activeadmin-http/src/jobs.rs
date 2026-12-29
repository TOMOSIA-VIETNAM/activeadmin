//! Actions run in the background: queued at once, with progress to look at and
//! a way to cancel. They run in this process, so a restart ends them.

use std::{
    collections::HashMap,
    io::Write,
    path::{Path as FsPath, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{extract::Path, http::StatusCode, routing, Json, Router};
use serde::Serialize;
use serde_json::{Map, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::request_context::RequestState;
use activeadmin_core::Action;
use activeadmin_core::{
    resource::{ActionContext, ActionFeedback, ActionResult},
    CustomAction, Id, Resource,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs", routing::get(list))
        .route("/jobs/{id}/cancel", routing::post(cancel))
        .route("/jobs/{id}/file", routing::get(file))
}

/// How long a finished job is kept to be looked at.
const KEEP: Duration = Duration::from_secs(60 * 60);
/// The most jobs kept, running or not.
const MOST: usize = 200;
/// The most jobs running at once: for one user, and in all.
const MOST_RUNNING_EACH: usize = 5;
const MOST_RUNNING: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Status {
    Running,
    /// All the batches have been tried.
    Done,
    Cancelled,
    /// Nothing came of it: see `failures`.
    Failed,
}

/// A batch that failed, and why.
#[derive(Clone, Debug, Serialize)]
pub(super) struct Failure {
    /// Counted from 1.
    pub batch: usize,
    /// How many records it held.
    pub count: usize,
    pub message: String,
}

/// What the panel shows of one run.
#[derive(Clone, Debug, Serialize)]
pub(super) struct Job {
    pub id: String,
    #[serde(skip)]
    pub pid: String,
    pub resource: String,
    pub action: String,
    /// What the button says, in the user's language.
    pub label: String,
    pub status: Status,
    pub total: usize,
    /// Records that went through, and those whose batch failed.
    pub done: usize,
    pub failed: usize,
    pub failures: Vec<Failure>,
    /// What the last batch that went well said.
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub feedback: Vec<ActionFeedback>,
    /// Seconds since 1970.
    pub started_at: u64,
    pub finished_at: Option<u64>,
    /// A file it made, to fetch until it expires.
    pub file: Option<Stored>,
}

/// A file a job made, as the panel shows it.
#[derive(Clone, Debug, Serialize)]
pub(super) struct Stored {
    pub name: String,
    /// Seconds since 1970.
    pub expires_at: u64,
}

struct Entry {
    job: Job,
    cancel: Arc<AtomicBool>,
    /// Where its file is kept.
    path: Option<std::path::PathBuf>,
}

/// The jobs of this process.
#[derive(Default)]
pub(super) struct Jobs(Mutex<Vec<Entry>>);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Jobs {
    fn all(&self) -> std::sync::MutexGuard<'_, Vec<Entry>> {
        // A panic while holding it leaves the list as it was; it's still fine to read.
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Keep `job`, and return what cancels it. Refused while too many are running.
    fn add(&self, job: Job) -> Result<Arc<AtomicBool>, Error> {
        let cancel = Arc::new(AtomicBool::new(false));
        let mut all = self.all();
        let running = || all.iter().filter(|e| e.job.finished_at.is_none());
        let theirs = running().filter(|e| e.job.pid == job.pid).count();
        if theirs >= MOST_RUNNING_EACH || running().count() >= MOST_RUNNING {
            return Err(Error::Request(
                StatusCode::TOO_MANY_REQUESTS,
                "jobs.too_many",
            ));
        }
        let old = now().saturating_sub(KEEP.as_secs());
        all.retain(|e| e.job.finished_at.is_none_or(|at| at >= old));
        // Over the limit, the oldest of those that have finished go first.
        while all.len() >= MOST {
            match all.iter().position(|e| e.job.finished_at.is_some()) {
                Some(at) => all.remove(at),
                None => break,
            };
        }
        all.push(Entry {
            job,
            cancel: cancel.clone(),
            path: None,
        });
        Ok(cancel)
    }

    fn change(&self, id: &str, how: impl FnOnce(&mut Job)) {
        if let Some(entry) = self.all().iter_mut().find(|e| e.job.id == id) {
            how(&mut entry.job);
        }
    }

    /// Whoever `pid` is, their jobs, the newest first.
    pub(super) fn of(&self, pid: &str) -> Vec<Job> {
        let mut jobs: Vec<_> = self
            .all()
            .iter()
            .filter(|e| e.job.pid == pid)
            .map(|e| e.job.clone())
            .collect();
        jobs.reverse();
        jobs
    }

    /// Ask the job to stop after the batch it is on. `false` if `pid` has no
    /// such job.
    fn cancel(&self, pid: &str, id: &str) -> bool {
        match self
            .all()
            .iter()
            .find(|e| e.job.id == id && e.job.pid == pid)
        {
            Some(entry) => {
                entry.cancel.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }
}

/// What a run needs, beyond the action.
pub(super) struct Plan {
    pub ids: Vec<Id>,
    pub parent: Option<activeadmin_core::ActionParent>,
    pub input: Map<String, Value>,
    pub headers: HashMap<String, String>,
    pub locale: String,
    pub label: String,
}

/// Queue `action` to run on `plan.ids`, and return the job that tracks it.
pub(super) fn start(
    state: AppState,
    admin: Admin,
    resource: Resource,
    action: CustomAction,
    plan: Plan,
) -> Result<Job, Error> {
    let Plan {
        ids,
        parent,
        input,
        headers,
        locale,
        label,
    } = plan;
    let job = Job {
        id: uuid::Uuid::new_v4().to_string(),
        pid: admin.pid.clone(),
        resource: resource.name.clone(),
        action: action.key.clone(),
        label,
        status: Status::Running,
        total: ids.len(),
        done: 0,
        failed: 0,
        failures: Vec::new(),
        message: None,
        feedback: Vec::new(),
        started_at: now(),
        finished_at: None,
        file: None,
    };
    let (id, jobs) = (job.id.clone(), state.jobs.clone());
    let cancel = jobs.add(job.clone())?;
    let size = action.chunk.unwrap_or(ids.len()).max(1);
    tokio::spawn(async move {
        let mut cancelled = false;
        // A standalone action has no records, and is one batch.
        let batches: Vec<Vec<Id>> = if ids.is_empty() {
            vec![Vec::new()]
        } else {
            ids.chunks(size).map(<[Id]>::to_vec).collect()
        };
        for (at, batch) in batches.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }
            let context = ActionContext {
                state: Value::Null,
                files: HashMap::new(),
                parent: parent.clone(),
                ctx: state.ctx.clone(),
                user_pid: admin.pid.clone(),
                locale: locale.clone(),
                headers: headers.clone(),
                ids: batch.clone(),
                input: input.clone(),
            };
            let count = batch.len();
            let runs = action.clone();
            // In a task of its own, so that a panic is a failed batch and not a job that never ends.
            let outcome = tokio::spawn(async move { runs.run(context).await }).await;
            match outcome {
                Ok(Ok(ActionResult {
                    message, feedback, ..
                })) => {
                    let done = format!("action:{}", action.key);
                    for id in &batch {
                        let actor = admin.actor(&state);
                        actor.note(&resource, *id, &done, None).await;
                        actor.publish(&resource, *id);
                    }
                    jobs.change(&id, |job| {
                        job.done += count;
                        job.message = Some(message);
                        job.feedback = feedback;
                    });
                }
                failed => {
                    let message = match failed {
                        Ok(Err(message)) => message,
                        _ => "stopped unexpectedly".to_string(),
                    };
                    tracing::error!(
                        "admin action `{}` of `{}`, batch {}: {message}",
                        action.key,
                        resource.name,
                        at + 1
                    );
                    jobs.change(&id, |job| {
                        job.failed += count;
                        job.failures.push(Failure {
                            batch: at + 1,
                            count,
                            message,
                        });
                    });
                }
            }
        }
        jobs.change(&id, |job| {
            job.status = if cancelled {
                Status::Cancelled
            } else {
                Status::Done
            };
            job.finished_at = Some(now());
        });
    });
    Ok(job)
}

/// `GET`: this user's jobs, the newest first.
pub(super) async fn list(admin: Admin, RequestState(state): RequestState) -> Json<Value> {
    Json(serde_json::json!({ "jobs": state.jobs.of(&admin.pid) }))
}

/// `POST`: stop a job of this user's after the batch it is on.
pub(super) async fn cancel(
    admin: Admin,
    RequestState(state): RequestState,
    Path(id): Path<String>,
) -> Result<StatusCode, Error> {
    if state.jobs.cancel(&admin.pid, &id) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Error::NotFound)
    }
}

/// What a job that makes a file tells the panel and is told by it.
pub(super) struct Progress {
    jobs: Arc<Jobs>,
    id: String,
    cancel: Arc<AtomicBool>,
}

impl Progress {
    pub(super) fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub(super) fn set_total(&self, total: usize) {
        self.jobs.change(&self.id, |job| job.total = total);
    }

    pub(super) fn add_done(&self, count: usize) {
        self.jobs.change(&self.id, |job| job.done += count);
    }
}

/// Where the files are kept: nothing else is in it. A name of this process's
/// own, which nobody else on the machine can have made first.
fn dir() -> &'static FsPath {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        std::env::temp_dir().join(format!("activeadmin-exports-{}", uuid::Uuid::new_v4()))
    })
}

/// Write `bytes` to a new file in `dir`, both for this process's user only.
fn keep(dir: &FsPath, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let mut folder = std::fs::DirBuilder::new();
    let mut file = std::fs::OpenOptions::new();
    file.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        folder.mode(0o700);
        file.mode(0o600);
    }
    // Made again if something has cleared the temporary directory.
    match folder.create(dir) {
        Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => return Err(error),
        _ => {}
    }
    let path = dir.join(name);
    file.open(&path)?.write_all(bytes)?;
    Ok(path)
}

/// Run `make`, which builds the bytes of a file called `name` (`None` if it
/// was cancelled), and keep the file for an hour.
pub(super) fn start_file<F, Fut>(
    state: AppState,
    admin: Admin,
    resource: Resource,
    action: &str,
    label: String,
    name: String,
    make: F,
) -> Result<Job, Error>
where
    F: FnOnce(Progress) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<Option<Vec<u8>>, String>> + Send + 'static,
{
    let job = Job {
        id: uuid::Uuid::new_v4().to_string(),
        pid: admin.pid.clone(),
        resource: resource.name.clone(),
        action: action.to_string(),
        label,
        status: Status::Running,
        total: 0,
        done: 0,
        failed: 0,
        failures: Vec::new(),
        message: None,
        feedback: Vec::new(),
        started_at: now(),
        finished_at: None,
        file: None,
    };
    let (id, jobs) = (job.id.clone(), state.jobs.clone());
    let cancel = jobs.add(job.clone())?;
    let progress = Progress {
        jobs: jobs.clone(),
        id: id.clone(),
        cancel,
    };
    tokio::spawn(async move {
        // In a task of its own, so that a panic ends the job rather than leave it running.
        let made = tokio::spawn(make(progress)).await;
        let stored = match made {
            Ok(Ok(Some(bytes))) => {
                let file = id.clone();
                match tokio::task::spawn_blocking(move || keep(dir(), &file, &bytes)).await {
                    Ok(written) => written.map_err(|e| e.to_string()),
                    Err(_) => Err("stopped unexpectedly".to_string()),
                }
            }
            Ok(Ok(None)) => {
                jobs.change(&id, |job| {
                    job.status = Status::Cancelled;
                    job.finished_at = Some(now());
                });
                return;
            }
            Ok(Err(message)) => Err(message),
            Err(_) => Err("stopped unexpectedly".to_string()),
        };
        match stored {
            Ok(path) => {
                let expires_at = now() + KEEP.as_secs();
                {
                    let mut all = jobs.all();
                    if let Some(entry) = all.iter_mut().find(|e| e.job.id == id) {
                        entry.path = Some(path.clone());
                        entry.job.file = Some(Stored { name, expires_at });
                        entry.job.status = Status::Done;
                        entry.job.finished_at = Some(now());
                    }
                }
                tokio::time::sleep(KEEP).await;
                let _ = tokio::fs::remove_file(&path).await;
                jobs.change(&id, |job| job.file = None);
            }
            Err(message) => {
                tracing::error!("admin job `{id}`: {message}");
                jobs.change(&id, |job| {
                    job.failures.push(Failure {
                        batch: 1,
                        count: job.total,
                        message,
                    });
                    job.status = Status::Failed;
                    job.finished_at = Some(now());
                });
            }
        }
    });
    Ok(job)
}

/// `GET`: the file a job of this user's made, until it expires.
pub(super) async fn file(
    admin: Admin,
    RequestState(state): RequestState,
    Path(id): Path<String>,
) -> Result<impl axum::response::IntoResponse, Error> {
    let found = state.jobs.all().iter().find_map(|e| {
        let stored = e.job.file.as_ref()?;
        if e.job.id != id || e.job.pid != admin.pid {
            return None;
        }
        Some((e.path.clone()?, stored.name.clone(), e.job.resource.clone()))
    });
    let (path, name, resource) = found.ok_or(Error::NotFound)?;
    // The right to the records may have been taken away since.
    admin.resource(&state, &resource, Action::Read).await?;
    let bytes = tokio::fs::read(&path).await.map_err(|_| Error::NotFound)?;
    Ok((
        [
            (
                axum::http::header::CONTENT_TYPE,
                "application/octet-stream".to_string(),
            ),
            (
                axum::http::header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        bytes,
    ))
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn files_are_for_this_user_only_and_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("activeadmin-test-{}", uuid::Uuid::new_v4()));
        let mode = |path: &FsPath| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let first = keep(&dir, "a", b"one").unwrap();
        assert_eq!((mode(&dir), mode(&first)), (0o700, 0o600));
        assert!(keep(&dir, "a", b"two").is_err());
        assert!(keep(&dir, "b", b"two").is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
