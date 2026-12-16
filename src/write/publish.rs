//! Saving as a draft, and publishing.

use serde_json::{Map, Value};

use super::{Actor, Failure};
use crate::resource::{DRAFT, PUBLISHED};
use crate::Resource;

impl Actor<'_> {
    /// Set the status and `published_at` of a record being saved, as `_publish`
    /// in `sent` says: `true` publishes, `false` takes it back, and without it
    /// a record stays as it is, a new one being a draft. `before` is the
    /// record as it was. Says what to note in the history, if the state changed.
    pub(crate) async fn publishing(
        &self,
        resource: &Resource,
        sent: &Map<String, Value>,
        input: &mut Map<String, Value>,
        before: Option<&Value>,
    ) -> Result<Option<&'static str>, Failure> {
        let Some((status, at)) = &resource.drafts else {
            return Ok(None);
        };
        let wanted = match sent.get("_publish") {
            None | Some(Value::Null) => None,
            Some(Value::Bool(publish)) => Some(*publish),
            Some(_) => {
                let message = self.messages.t("errors.invalid", &[("field", "_publish")]);
                return Err(Failure::Invalid(Map::from_iter([(
                    "_publish".to_string(),
                    message.into(),
                )])));
            }
        };
        let published = before.is_some_and(|row| row[status.as_str()] == PUBLISHED);
        let publish = match (wanted, before) {
            // A new record is a draft until it's said otherwise.
            (None, None) => {
                input.insert(status.clone(), DRAFT.into());
                input.insert(at.clone(), Value::Null);
                return Ok(None);
            }
            (None, Some(_)) => return Ok(None),
            (Some(publish), _) => publish,
        };
        // Already so: nothing to do, and nothing to be allowed.
        if publish == published {
            if before.is_none() {
                input.insert(status.clone(), DRAFT.into());
                input.insert(at.clone(), Value::Null);
            }
            return Ok(None);
        }
        if let Some(gate) = &resource.publisher {
            if !gate.passes(self.ctx, self.pid).await {
                return Err(Failure::NotAllowed);
            }
        }
        if publish {
            input.insert(status.clone(), PUBLISHED.into());
            input.insert(at.clone(), resource.now(at));
            Ok(Some("publish"))
        } else {
            input.insert(status.clone(), DRAFT.into());
            input.insert(at.clone(), Value::Null);
            Ok(Some("unpublish"))
        }
    }
}
