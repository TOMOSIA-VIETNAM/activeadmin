//! An edit the form saved by itself, and the editing session it's part of.

use serde_json::{Map, Value};

use super::{Actor, Failure};
use crate::{resource::PUBLISHED, Resource};

/// The key of the input that names the session.
const KEY: &str = "_autosave";

impl Actor<'_> {
    /// The editing session `sent` belongs to, if it's an autosave. The history
    /// and the versions fold what one session saves into one.
    ///
    /// The id is the client's own. It only ever matches what the same user
    /// autosaved last on the same record, so it can't reach anything else.
    pub(crate) fn autosave_session(
        &self,
        resource: &Resource,
        sent: &Map<String, Value>,
        before: &Value,
    ) -> Result<Option<String>, Failure> {
        let session = match sent.get(KEY) {
            None | Some(Value::Null) => return Ok(None),
            Some(session) => session.as_str(),
        };
        let usable = |id: &&str| {
            (16..=64).contains(&id.len())
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        let session = session
            .filter(usable)
            .filter(|_| resource.autosave.is_some());
        let publishing = sent
            .get("_publish")
            .is_some_and(|publish| !publish.is_null());
        let Some(session) = session.filter(|_| !publishing) else {
            return Err(self.autosave_refused("errors.invalid"));
        };
        // Half-typed text mustn't go live.
        let published = resource
            .drafts
            .as_ref()
            .is_some_and(|(status, _)| before[status.as_str()] == PUBLISHED);
        if published {
            return Err(self.autosave_refused("errors.autosave_published"));
        }
        Ok(Some(session.to_string()))
    }

    fn autosave_refused(&self, message: &str) -> Failure {
        let message = self.messages.t(message, &[("field", KEY)]);
        Failure::Invalid(Map::from_iter([(KEY.to_string(), message.into())]))
    }
}
