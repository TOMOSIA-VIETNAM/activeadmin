//! Short-lived, single-use continuations. The browser holds only the key.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde_json::Value;
use uuid::Uuid;

use crate::{ActionParent, Id};

const KEEP: Duration = Duration::from_secs(15 * 60);
const MAX_STEPS: usize = 512;
const MAX_STATE: usize = 64 * 1024;

#[derive(Default)]
pub(super) struct Steps(Mutex<HashMap<Uuid, Step>>);

struct Step {
    expires: Instant,
    pid: String,
    resource: String,
    action: String,
    ids: Vec<Id>,
    state: Value,
    parent: Option<ActionParent>,
}

pub(super) struct Owner<'a> {
    pub pid: &'a str,
    pub resource: &'a str,
    pub action: &'a str,
}

impl Step {
    fn belongs_to(&self, owner: &Owner<'_>) -> bool {
        self.expires > Instant::now()
            && self.pid == owner.pid
            && self.resource == owner.resource
            && self.action == owner.action
    }
}

impl Steps {
    pub(super) fn keep(
        &self,
        owner: Owner<'_>,
        ids: Vec<Id>,
        state: Value,
        parent: Option<ActionParent>,
    ) -> Option<Uuid> {
        if serde_json::to_vec(&state).ok()?.len() > MAX_STATE {
            return None;
        }
        let mut steps = self.0.lock().ok()?;
        let now = Instant::now();
        steps.retain(|_, step| step.expires > now);
        if steps.len() >= MAX_STEPS {
            return None;
        }
        let token = Uuid::new_v4();
        steps.insert(
            token,
            Step {
                expires: now + KEEP,
                pid: owner.pid.to_owned(),
                resource: owner.resource.to_owned(),
                action: owner.action.to_owned(),
                ids,
                state,
                parent,
            },
        );
        Some(token)
    }

    pub(super) fn records(
        &self,
        token: Uuid,
        owner: &Owner<'_>,
    ) -> Option<(Vec<Id>, Option<ActionParent>)> {
        let steps = self.0.lock().ok()?;
        steps
            .get(&token)
            .filter(|step| step.belongs_to(owner))
            .map(|step| (step.ids.clone(), step.parent.clone()))
    }

    pub(super) fn take(&self, token: Uuid, owner: &Owner<'_>) -> Option<Value> {
        let mut steps = self.0.lock().ok()?;
        steps.get(&token).filter(|step| step.belongs_to(owner))?;
        steps.remove(&token).map(|step| step.state)
    }
}
