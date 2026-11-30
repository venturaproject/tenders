use crate::domain::tenders::repository::TenderSyncRepository;
use std::sync::Arc;

use crate::{core::errors::CoreResult, domain::tenders::repository::TenderSyncRun};

use super::providers::{self, TenderSourceAdapter};

pub struct TenderSyncHistoryService {
    repository: Arc<dyn TenderSyncRepository>,
}

impl TenderSyncHistoryService {
    pub fn new(repository: Arc<dyn TenderSyncRepository>) -> Self {
        Self { repository }
    }

    pub async fn recent(&self, limit: i64) -> CoreResult<Vec<TenderSyncRun>> {
        self.repository.recent_runs(limit).await
    }
}

/// Pull provider data, map it to the canonical model, and coordinate persistence.
pub async fn sync_once(
    repository: &dyn TenderSyncRepository,
    sources: &[std::sync::Arc<dyn TenderSourceAdapter>],
) -> anyhow::Result<usize> {
    let run_id = repository.start_run().await?;
    let result = sync_sources(repository, sources).await;
    match result {
        Ok(processed) => {
            repository.finish_run(run_id, processed).await?;
            Ok(processed)
        }
        Err(error) => {
            if let Err(record_error) = repository.fail_run(run_id, &format!("{error:#}")).await {
                tracing::error!(%record_error, "failed to record tender sync failure");
            }
            Err(error)
        }
    }
}

async fn sync_sources(
    repository: &dyn TenderSyncRepository,
    sources: &[std::sync::Arc<dyn TenderSourceAdapter>],
) -> anyhow::Result<usize> {
    let tenders = providers::fetch_all(sources)
        .await
        .map_err(anyhow::Error::msg)?;
    repository.import_batch(&tenders).await.map_err(Into::into)
}
