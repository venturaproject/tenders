use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::entities::Job;
use crate::core::errors::CoreResult;

#[async_trait]
pub trait JobRepository: Send + Sync {
    async fn create(&self, job: Job) -> CoreResult<()>;
    async fn find(&self, id: Uuid) -> CoreResult<Option<Job>>;
    async fn update(&self, job: Job) -> CoreResult<()>;
    /// Persist terminal state and any durable completion side effect atomically.
    /// Returns true when delivery was durably queued; memory adapters may use
    /// the default implementation and deliver through the application port.
    async fn complete(&self, job: Job, _webhook_url: Option<&str>) -> CoreResult<bool> {
        self.update(job).await?;
        Ok(false)
    }
    /// All jobs, newest first.
    async fn list(&self) -> CoreResult<Vec<Job>>;
    /// Delete completed/failed jobs created before `cutoff` (running jobs are
    /// always kept). With `dry_run`, count the matches without deleting.
    /// Returns the number removed (or that would be removed).
    async fn prune_terminal(&self, cutoff: DateTime<Utc>, dry_run: bool) -> CoreResult<u64>;

    /// Mark every `pending` / `running` job as `failed` — called once at
    /// startup so a job whose in-flight task was lost to a restart doesn't
    /// stay "running" forever. Returns the count reconciled.
    async fn fail_interrupted(&self) -> CoreResult<u64>;
}
