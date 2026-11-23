use crate::{
    DurableQueue, Error, Job, Queue, ReservedJob, Result,
    database::{Attributes, Column, ColumnType, Database, Migration, Query, Table},
};
use serde_json::json;

pub struct QueueMigration;
impl Migration for QueueMigration {
    fn name(&self) -> &'static str {
        "create_database_queue"
    }
    fn up(&self, database: &mut dyn Database) -> Result<()> {
        database.create_table(&Table {
            name: "jobs".into(),
            columns: [
                ("queue", ColumnType::Text),
                ("payload", ColumnType::Json),
                ("available_at", ColumnType::Integer),
                ("attempt", ColumnType::Integer),
                ("failed", ColumnType::Boolean),
                ("error", ColumnType::Text),
            ]
            .into_iter()
            .map(|(name, kind)| Column {
                name: name.into(),
                kind,
                nullable: false,
            })
            .collect(),
            unique: vec![],
        })
    }
}

/// A durable queue sharing its caller's database transaction, suitable for an outbox.
pub struct DatabaseQueue<'a> {
    database: &'a mut dyn Database,
}
impl<'a> DatabaseQueue<'a> {
    pub fn new(database: &'a mut dyn Database) -> Self {
        Self { database }
    }
    pub fn failed(&self, queue: &str) -> Result<Vec<Attributes>> {
        self.database.query(
            "jobs",
            &Query {
                equals: json!({"queue":queue,"failed":true})
                    .as_object()
                    .unwrap()
                    .clone(),
                ..Query::default()
            },
        )
    }
}
impl Queue for DatabaseQueue<'_> {
    fn push(&mut self, queue: &str, job: Job) -> Result<()> {
        self.database.insert("jobs", json!({"queue":queue,"payload":job,"available_at":0,"attempt":0,"failed":false,"error":""}).as_object().unwrap())?;
        Ok(())
    }
    fn pop(&mut self, queue: &str) -> Result<Option<Job>> {
        let Some(reserved) = self.reserve(queue, 0, 1)? else {
            return Ok(None);
        };
        self.acknowledge(&reserved)?;
        Ok(Some(reserved.job))
    }
}
impl DurableQueue for DatabaseQueue<'_> {
    fn reserve(
        &mut self,
        queue: &str,
        now: u64,
        lease_seconds: u64,
    ) -> Result<Option<ReservedJob>> {
        if lease_seconds == 0 {
            return Err(Error::Invalid("lease must be positive".into()));
        }
        let deadline = now
            .checked_add(lease_seconds)
            .and_then(|time| i64::try_from(time).ok())
            .ok_or_else(|| Error::Invalid("queue time overflow".into()))?;
        let mut reserved = None;
        self.database.transaction(&mut |database| {
            let mut offset = 0;
            loop {
                let rows = database.query(
                    "jobs",
                    &Query {
                        equals: json!({"queue":queue,"failed":false})
                            .as_object()
                            .unwrap()
                            .clone(),
                        limit: Some(128),
                        offset,
                        ..Query::default()
                    },
                )?;
                let count = rows.len();
                for row in rows {
                    if row["available_at"].as_u64().is_some_and(|time| time > now) {
                        continue;
                    }
                    let id = row["id"]
                        .as_i64()
                        .ok_or_else(|| Error::Invalid("job requires id".into()))?;
                    let attempt = row["attempt"]
                        .as_u64()
                        .and_then(|number| u32::try_from(number).ok())
                        .and_then(|number| number.checked_add(1))
                        .ok_or_else(|| Error::Invalid("job attempt overflow".into()))?;
                    database.update(
                        "jobs",
                        id,
                        json!({"attempt":attempt,"available_at":deadline})
                            .as_object()
                            .unwrap(),
                    )?;
                    reserved = Some(ReservedJob {
                        id,
                        attempt,
                        job: serde_json::from_value(row["payload"].clone())?,
                    });
                    return Ok(());
                }
                if count < 128 {
                    return Ok(());
                }
                offset = offset
                    .checked_add(128)
                    .ok_or_else(|| Error::Invalid("queue offset overflow".into()))?;
            }
        })?;
        Ok(reserved)
    }
    fn acknowledge(&mut self, reserved: &ReservedJob) -> Result<()> {
        self.database.transaction(&mut |database| {
            let row = database
                .find("jobs", reserved.id)?
                .ok_or_else(|| Error::Invalid("stale job reservation".into()))?;
            if row["attempt"].as_u64() != Some(u64::from(reserved.attempt))
                || row["failed"] != false
            {
                return Err(Error::Invalid("stale job reservation".into()));
            }
            database.delete("jobs", reserved.id)
        })
    }
    fn release(
        &mut self,
        reserved: &ReservedJob,
        available_at: u64,
        error: &str,
        max_attempts: u32,
    ) -> Result<()> {
        let available_at = i64::try_from(available_at)
            .map_err(|_| Error::Invalid("queue time overflow".into()))?;
        if !self.database.compare_and_swap("jobs", reserved.id, json!({"attempt":reserved.attempt,"failed":false}).as_object().unwrap(), json!({"available_at":available_at,"error":error,"failed":reserved.attempt>=max_attempts}).as_object().unwrap())? { return Err(Error::Invalid("stale job reservation".into())); }
        Ok(())
    }
}
