use std::sync::Arc;

use async_trait::async_trait;
use uuid::Uuid;

use crate::core::errors::CoreResult;

use super::providers::TenderSourceAdapter;

/// Identity that requested a manual sync. OAuth clients are deliberately not
/// represented as dashboard users.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ManualSyncRequester {
    User(Uuid),
    ApiClient(Uuid),
}

#[derive(Clone, Copy, Debug)]
pub struct ManualSyncJob {
    pub id: Uuid,
}

#[derive(Clone, Debug)]
pub struct ManualSyncJobStatus {
    pub id: Uuid,
    pub status: String,
    pub requested_at: chrono::DateTime<chrono::Utc>,
    pub started_at: Option<chrono::DateTime<chrono::Utc>>,
    pub finished_at: Option<chrono::DateTime<chrono::Utc>>,
    pub tenders_processed: Option<i32>,
    /// Only returned to the dashboard user who requested the sync.
    pub error: Option<String>,
}

#[async_trait]
pub trait ManualSyncQueue: Send + Sync {
    async fn enqueue(&self, requester: ManualSyncRequester) -> CoreResult<Uuid>;
    async fn find_for_requester(
        &self,
        id: Uuid,
        requester: ManualSyncRequester,
    ) -> CoreResult<Option<ManualSyncJobStatus>>;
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

    pub async fn enqueue(&self, requester: ManualSyncRequester) -> CoreResult<Uuid> {
        self.queue.enqueue(requester).await
    }

    pub async fn find_for_requester(
        &self,
        id: Uuid,
        requester: ManualSyncRequester,
    ) -> CoreResult<Option<ManualSyncJobStatus>> {
        self.queue.find_for_requester(id, requester).await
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
