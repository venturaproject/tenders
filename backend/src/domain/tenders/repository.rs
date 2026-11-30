use async_trait::async_trait;

use super::entities::Tender;
use crate::core::errors::CoreResult;

#[derive(Clone, Debug)]
pub struct TenderSyncRun {
    pub id: i64,
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub finished_at: Option<chrono::DateTime<chrono::Utc>>,
    pub status: String,
    pub tenders_processed: i32,
    pub error: Option<String>,
}

/// Persistence port for the import use case. Implementations must commit tender
/// upserts and in-database notifications atomically and idempotently.
#[async_trait]
pub trait TenderSyncRepository: Send + Sync {
    async fn start_run(&self) -> CoreResult<i64>;
    /// Mark runs left open by a terminated process as interrupted. Callers
    /// must hold the cross-process sync lease before recovering them.
    async fn fail_interrupted_runs(&self) -> CoreResult<usize>;
    async fn import_batch(&self, tenders: &[Tender]) -> CoreResult<usize>;
    async fn finish_run(&self, id: i64, processed: usize) -> CoreResult<()>;
    async fn fail_run(&self, id: i64, message: &str) -> CoreResult<()>;
    async fn recent_runs(&self, limit: i64) -> CoreResult<Vec<TenderSyncRun>>;
}
