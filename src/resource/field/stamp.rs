//! A checkbox kept as the moment it was ticked.
//!
//! The column holds a time or nothing. The form and API clients send a
//! boolean: `true` writes the time, `false` writes nothing, and `true` for
//! what is already ticked keeps its time. The record reads back with the
//! time, so a client may also send that, as it is, to say "leave it".

use sea_orm::prelude::DateTimeUtc;
use serde_json::Value;

use super::{constraints::Complaint, datetime::utc};
use crate::resource::{Field, Kind};

impl Field {
    /// What to store for `sent`, given what's `stored` now (`None` for a
    /// record not yet saved), as a UTC time.
    pub(crate) fn stamped(
        &self,
        sent: Option<&Value>,
        stored: Option<&Value>,
    ) -> Result<Value, Complaint> {
        let kept = stored.and_then(Value::as_str).and_then(utc);
        match sent {
            None | Some(Value::Null | Value::Bool(false)) => Ok(Value::Null),
            Some(Value::Bool(true)) => Ok(kept.unwrap_or_else(now).into()),
            // The time as it was read back: only the one stored.
            Some(Value::String(text)) if kept.is_some() && utc(text) == kept => Ok(kept.into()),
            Some(_) => Err("errors.invalid".into()),
        }
    }

    /// Why a stamp can't work on its column, if it can't.
    pub(crate) fn bad_stamp(&self, nullable: Option<bool>) -> Option<&'static str> {
        (self.kind == Kind::Stamp && nullable == Some(false))
            .then_some("needs a column that can be NULL, since unticked writes nothing")
    }
}

/// This moment, the way a datetime is written, in UTC.
fn now() -> String {
    let moment = DateTimeUtc::from(std::time::SystemTime::now());
    format!("{}Z", moment.format("%Y-%m-%dT%H:%M:%S%.6f"))
}
