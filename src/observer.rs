use crate::{Media, Scheduling, library::outbox_name};
use serde_json::json;
use spatie_laravel_contracts::{
    Job, Queue, Result,
    database::{Database, Deletion, ModelObserver, ModelRef, Query},
    queue::DatabaseQueue,
};

/// Register in `Model::observers` once. Hard deletion then removes related media
/// transactionally and schedules exact-key file cleanup after commit.
pub struct MediaObserver {
    pub queue: String,
}
impl Default for MediaObserver {
    fn default() -> Self {
        Self {
            queue: "media".into(),
        }
    }
}
impl ModelObserver for MediaObserver {
    fn deleted(
        &self,
        database: &mut dyn Database,
        owner: &ModelRef,
        deletion: Deletion,
    ) -> Result<()> {
        if deletion.soft || deletion.preserve_related {
            return Ok(());
        }
        loop {
            let rows = database.query(
                "media",
                &Query {
                    equals: json!({"owner_kind":owner.kind,"owner_id":owner.id})
                        .as_object()
                        .unwrap()
                        .clone(),
                    limit: Some(128),
                    ..Query::default()
                },
            )?;
            if rows.is_empty() {
                return Ok(());
            }
            for row in rows {
                let media: Media = serde_json::from_value(row["data"].clone())?;
                DatabaseQueue::new(database).push(
                    &outbox_name(Scheduling::Immediate, &self.queue),
                    Job {
                        name: "media.cleanup".into(),
                        payload: serde_json::to_value(&media)?,
                    },
                )?;
                database.delete("media", media.id)?;
            }
        }
    }
}
