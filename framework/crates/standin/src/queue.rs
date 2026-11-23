use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use spatie_laravel_contracts::{DurableQueue, Error, Job, Queue, ReservedJob, Result};
use std::{path::Path, time::Duration};

pub struct SqliteQueue {
    connection: Connection,
}
impl SqliteQueue {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let connection = Connection::open(path).map_err(backend)?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(backend)?;
        connection.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS queue_jobs (id INTEGER PRIMARY KEY AUTOINCREMENT, queue TEXT NOT NULL, payload TEXT NOT NULL, available_at INTEGER NOT NULL DEFAULT 0, attempt INTEGER NOT NULL DEFAULT 0, failed INTEGER NOT NULL DEFAULT 0, error TEXT); CREATE INDEX IF NOT EXISTS queue_available ON queue_jobs(queue,failed,available_at);").map_err(backend)?;
        Ok(Self { connection })
    }
    pub fn failed_jobs(&self) -> Result<Vec<(i64, Job, String)>> {
        let mut statement = self
            .connection
            .prepare("SELECT id,payload,error FROM queue_jobs WHERE failed=1 ORDER BY id")
            .map_err(backend)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(backend)?;
        rows.map(|row| {
            let (id, json, error) = row.map_err(backend)?;
            Ok((id, serde_json::from_str(&json)?, error))
        })
        .collect()
    }
}
impl Queue for SqliteQueue {
    fn push(&mut self, queue: &str, job: Job) -> Result<()> {
        self.connection
            .execute(
                "INSERT INTO queue_jobs(queue,payload) VALUES (?1,?2)",
                params![queue, serde_json::to_string(&job)?],
            )
            .map_err(backend)?;
        Ok(())
    }
    /// Destructive compatibility operation. Durable workers must use reserve/acknowledge.
    fn pop(&mut self, queue: &str) -> Result<Option<Job>> {
        let json: Option<String> = self.connection.query_row("DELETE FROM queue_jobs WHERE id=(SELECT id FROM queue_jobs WHERE queue=?1 AND failed=0 AND available_at=0 ORDER BY id LIMIT 1) RETURNING payload",[queue],|row| row.get(0)).optional().map_err(backend)?;
        json.map(|json| serde_json::from_str(&json).map_err(Error::from))
            .transpose()
    }
}
impl DurableQueue for SqliteQueue {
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
            .and_then(|value| i64::try_from(value).ok())
            .ok_or_else(|| Error::Invalid("queue time overflow".into()))?;
        let now = i64::try_from(now).map_err(|_| Error::Invalid("queue time overflow".into()))?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(backend)?;
        let row: Option<(i64,String,u32)> = transaction.query_row("UPDATE queue_jobs SET attempt=attempt+1, available_at=?1 WHERE id=(SELECT id FROM queue_jobs WHERE queue=?2 AND failed=0 AND available_at<=?3 ORDER BY id LIMIT 1) RETURNING id,payload,attempt",params![deadline,queue,now],|row| Ok((row.get(0)?,row.get(1)?,row.get(2)?))).optional().map_err(backend)?;
        let reserved = row
            .map(|(id, json, attempt)| -> Result<ReservedJob> {
                Ok(ReservedJob {
                    id,
                    attempt,
                    job: serde_json::from_str(&json)?,
                })
            })
            .transpose()?;
        transaction.commit().map_err(backend)?;
        Ok(reserved)
    }
    fn acknowledge(&mut self, reserved: &ReservedJob) -> Result<()> {
        let count = self
            .connection
            .execute(
                "DELETE FROM queue_jobs WHERE id=?1 AND attempt=?2 AND failed=0",
                params![reserved.id, reserved.attempt],
            )
            .map_err(backend)?;
        if count == 0 {
            return Err(Error::Invalid("stale job reservation".into()));
        }
        Ok(())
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
        let count = self.connection.execute("UPDATE queue_jobs SET available_at=?1,error=?2,failed=?3 WHERE id=?4 AND attempt=?5 AND failed=0",params![available_at,error,reserved.attempt >= max_attempts,reserved.id,reserved.attempt]).map_err(backend)?;
        if count == 0 {
            return Err(Error::Invalid("stale job reservation".into()));
        }
        Ok(())
    }
}
fn backend(error: rusqlite::Error) -> Error {
    Error::Backend(error.to_string())
}
