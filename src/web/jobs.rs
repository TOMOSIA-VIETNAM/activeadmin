//! Actions run in the background: queued at once, with progress to look at and
//! a way to cancel. They run in this process, so a restart ends them.

use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Serialize;
use serde_json::{Map, Value};

use super::{auth::Admin, error::Error, StationState};
use crate::{
    resource::{ActionContext, ActionResult},
    CustomAction, Id, Resource,
};

/// How long a finished job is kept to be looked at.
const KEEP: Duration = Duration::from_secs(60 * 60);
/// The most jobs kept, running or not.
const MOST: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Status {
    Running,
    /// All the batches have been tried.
    Done,
    Cancelled,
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
    /// Seconds since 1970.
    pub started_at: u64,
    pub finished_at: Option<u64>,
}

struct Entry {
    job: Job,
    cancel: Arc<AtomicBool>,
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

    fn add(&self, job: Job) -> Arc<AtomicBool> {
        let cancel = Arc::new(AtomicBool::new(false));
        let mut all = self.all();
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
        });
        cancel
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
    pub input: Map<String, Value>,
    pub headers: HashMap<String, String>,
    pub locale: String,
    pub label: String,
}

/// Queue `action` to run on `plan.ids`, and return the job that tracks it.
pub(super) fn start(
    state: StationState,
    admin: Admin,
    resource: Resource,
    action: CustomAction,
    plan: Plan,
) -> Job {
    let Plan {
        ids,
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
        started_at: now(),
        finished_at: None,
    };
    let (id, jobs) = (job.id.clone(), state.jobs.clone());
    let cancel = jobs.add(job.clone());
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
                Ok(Ok(ActionResult { message, .. })) => {
                    let done = format!("action:{}", action.key);
                    for id in &batch {
                        admin.actor(&state).note(&resource, *id, &done, None).await;
                    }
                    jobs.change(&id, |job| {
                        job.done += count;
                        job.message = Some(message);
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
    job
}

/// `GET`: this user's jobs, the newest first.
pub(super) async fn list(admin: Admin, State(state): State<StationState>) -> Json<Value> {
    Json(serde_json::json!({ "jobs": state.jobs.of(&admin.pid) }))
}

/// `POST`: stop a job of this user's after the batch it is on.
pub(super) async fn cancel(
    admin: Admin,
    State(state): State<StationState>,
    Path(id): Path<String>,
) -> Result<StatusCode, Error> {
    if state.jobs.cancel(&admin.pid, &id) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Error::NotFound)
    }
}
