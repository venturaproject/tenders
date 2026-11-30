use std::sync::Arc;

use async_trait::async_trait;
use serde::Serialize;
use uuid::Uuid;

use crate::core::errors::{CoreError, CoreResult};

#[derive(Debug, Serialize)]
pub struct FailedWebhook {
    pub id: Uuid,
    pub event_type: String,
    pub aggregate_id: Uuid,
    pub attempt_count: i32,
    pub last_error: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[async_trait]
pub trait WebhookOutboxRepository: Send + Sync {
    async fn exhausted(&self, limit: i64) -> CoreResult<Vec<FailedWebhook>>;
    async fn retry(&self, id: Uuid) -> CoreResult<bool>;
}

pub struct WebhookOutboxService {
    repository: Arc<dyn WebhookOutboxRepository>,
}

impl WebhookOutboxService {
    pub fn new(repository: Arc<dyn WebhookOutboxRepository>) -> Self {
        Self { repository }
    }

    pub async fn exhausted(&self) -> CoreResult<Vec<FailedWebhook>> {
        self.repository.exhausted(200).await
    }

    pub async fn retry(&self, id: Uuid) -> CoreResult<()> {
        if self.repository.retry(id).await? {
            Ok(())
        } else {
            Err(CoreError::NotFound(format!("Exhausted webhook {id}")))
        }
    }
}
