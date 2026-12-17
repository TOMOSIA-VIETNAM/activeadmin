//! What differs between two versions of a record.

use std::borrow::Cow;

use serde_json::{json, Map, Value};

use super::{Kind, Resource};

impl Resource {
    /// The fields the panel can write whose value differs, each as
    /// `[before, after]`. A password is only noted as changed, never quoted.
    pub(crate) fn changes(&self, before: &Value, after: &Value) -> Map<String, Value> {
        self.fields
            .iter()
            .filter(|f| f.writable() && !f.virtual_input && f.through.is_none())
            .filter_map(|f| {
                let (former, current) = if f.kind == Kind::Location {
                    (
                        Cow::Owned(f.location_at(before)),
                        Cow::Owned(f.location_at(after)),
                    )
                } else if let Some(reference) = &f.reference {
                    (
                        Cow::Owned(reference.value_at(f, before)),
                        Cow::Owned(reference.value_at(f, after)),
                    )
                } else {
                    (
                        Cow::Borrowed(&before[&f.key]),
                        Cow::Borrowed(&after[&f.key]),
                    )
                };
                if former == current {
                    return None;
                }
                let change = if f.kind == Kind::Password {
                    Value::Null
                } else {
                    json!([former, current])
                };
                Some((f.key.clone(), change))
            })
            .collect()
    }
}
