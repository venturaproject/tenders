use std::sync::Arc;

use async_trait::async_trait;
use uuid::Uuid;

use crate::core::errors::CoreResult;

use super::providers::TenderSourceAdapter;

#[derive(Clone, Copy, Debug)]
pub struct ManualSyncJob {
    pub id: Uuid,
}

#[async_trait]
pub trait ManualSyncQueue: Send + Sync {
    async fn enqueue(&self, user_id: Uuid) -> CoreResult<Uuid>;
    async fn claim_next(&self) -> CoreResult<Option<ManualSyncJob>>;
    async fn retry(&self, id: Uuid) -> CoreResult<()>;
    async fn complete(&self, id: Uuid, result: Result<usize, String>) -> CoreResult<()>;
}

#[async_trait]
pub trait TenderSyncRunner: Send + Sync {
    /// `None` means another scheduled or manual sync currently owns the lease.
    async fn run(&self, sources: &[Arc<dyn TenderSourceAdapter>]) -> CoreResult<Option<usize>>;
}

pub struct ManualTenderSyncService {
    queue: Arc<dyn ManualSyncQueue>,
    runner: Arc<dyn TenderSyncRunner>,
    sources: Vec<Arc<dyn TenderSourceAdapter>>,
}

impl ManualTenderSyncService {
    pub fn new(
        queue: Arc<dyn ManualSyncQueue>,
        runner: Arc<dyn TenderSyncRunner>,
        sources: Vec<Arc<dyn TenderSourceAdapter>>,
    ) -> Self {
        Self {
            queue,
            runner,
            sources,
        }
    }

    pub async fn enqueue(&self, user_id: Uuid) -> CoreResult<Uuid> {
        self.queue.enqueue(user_id).await
    }

    /// Claims and processes at most one durable request. Returns `false` if
    /// the queue is empty.
    pub async fn process_next(&self) -> CoreResult<bool> {
        let Some(job) = self.queue.claim_next().await? else {
            return Ok(false);
        };

        match self.runner.run(&self.sources).await {
            Ok(Some(count)) => self.queue.complete(job.id, Ok(count)).await?,
            Ok(None) => self.queue.retry(job.id).await?,
            Err(error) => self.queue.complete(job.id, Err(error.to_string())).await?,
        }
        Ok(true)
    }
}
