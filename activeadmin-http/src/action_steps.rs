//! Short-lived, single-use continuations. The browser holds only the key.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde_json::Value;
use uuid::Uuid;

use activeadmin_core::{ActionParent, Id};

const KEEP: Duration = Duration::from_secs(15 * 60);
/// Most steps kept for one user; a further one takes the place of their oldest.
const MAX_STEPS_EACH: usize = 32;
/// Most steps kept in all, to bound the memory they take.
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
        if let Some(crowded) = crowded_out(&steps, owner.pid) {
            steps.remove(&crowded);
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

/// The step that makes room for another of `pid`'s, if there's no room: the
/// oldest of theirs, or of whoever has the most when it's full for everyone.
fn crowded_out(steps: &HashMap<Uuid, Step>, pid: &str) -> Option<Uuid> {
    let mut held: HashMap<&str, usize> = HashMap::new();
    for step in steps.values() {
        *held.entry(&step.pid).or_default() += 1;
    }
    let from = if held.get(pid).is_some_and(|count| *count >= MAX_STEPS_EACH) {
        pid
    } else if steps.len() >= MAX_STEPS {
        held.into_iter().max_by_key(|(_, count)| *count)?.0
    } else {
        return None;
    };
    steps
        .iter()
        .filter(|(_, step)| step.pid == from)
        .min_by_key(|(_, step)| step.expires)
        .map(|(token, _)| *token)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owner(pid: &str) -> Owner<'_> {
        Owner {
            pid,
            resource: "products",
            action: "apply",
        }
    }

    fn keep(steps: &Steps, pid: &str) -> Uuid {
        steps
            .keep(owner(pid), Vec::new(), Value::Null, None)
            .expect("room for a step")
    }

    #[test]
    fn a_user_with_many_steps_loses_their_own_oldest() {
        let steps = Steps::default();
        let theirs = keep(&steps, "second");
        let first = keep(&steps, "first");
        // So that it's the oldest on a coarse clock too.
        std::thread::sleep(Duration::from_millis(5));
        let next = keep(&steps, "first");
        for _ in 2..MAX_STEPS_EACH {
            keep(&steps, "first");
        }
        assert!(steps.records(first, &owner("first")).is_some());
        let last = keep(&steps, "first");
        assert!(steps.records(first, &owner("first")).is_none());
        assert!(steps.records(next, &owner("first")).is_some());
        assert!(steps.records(last, &owner("first")).is_some());
        assert!(steps.records(theirs, &owner("second")).is_some());
        let another = keep(&steps, "second");
        assert!(steps.records(another, &owner("second")).is_some());
    }

    #[test]
    fn when_full_the_user_with_the_most_makes_room() {
        let steps = Steps::default();
        let lone = keep(&steps, "lone");
        for user in 0..MAX_STEPS / MAX_STEPS_EACH {
            for _ in 0..MAX_STEPS_EACH {
                keep(&steps, &format!("user{user}"));
            }
        }
        assert_eq!(steps.0.lock().unwrap().len(), MAX_STEPS);
        let new = keep(&steps, "new");
        assert_eq!(steps.0.lock().unwrap().len(), MAX_STEPS);
        assert!(steps.records(lone, &owner("lone")).is_some());
        assert!(steps.records(new, &owner("new")).is_some());
    }
}
