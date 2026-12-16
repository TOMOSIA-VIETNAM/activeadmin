//! Keeping a version of each record saved.

use serde_json::Value;

use super::Actor;
use crate::{versions, Id, Resource};

impl Actor<'_> {
    /// Keep what `row` holds as a version of the record, if the resource keeps
    /// versions. `before` is the record as it was, for the first version of
    /// one that existed before. A failure is logged, and the save stands.
    pub(crate) async fn keep_version(
        &self,
        resource: &Resource,
        id: Id,
        before: Option<&Value>,
        row: &Value,
    ) {
        let (Some(most), Some(repo)) = (resource.versions, &self.station.versions) else {
            return;
        };
        let kept = versions::keep(
            &**repo,
            &self.ctx.db,
            versions::Saving {
                resource: &resource.name,
                record: id,
                pid: self.pid,
                most,
            },
            before.map(|row| resource.snapshot_of(row)),
            resource.snapshot_of(row),
        )
        .await;
        if let Err(error) = kept {
            tracing::error!(target: "loco_rs::stationmaster", %error, "couldn't keep a version of a record");
        }
    }
}
