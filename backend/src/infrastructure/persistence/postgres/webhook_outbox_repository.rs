use async_trait::async_trait;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::{
    application::processing::outbox::{FailedWebhook, WebhookOutboxRepository},
    errors::AppResult,
};

pub struct PgWebhookOutboxRepository {
    pool: PgPool,
}

impl PgWebhookOutboxRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(FromRow)]
struct FailedWebhookRow {
    id: Uuid,
    event_type: String,
    aggregate_id: Uuid,
    attempt_count: i32,
    last_error: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[async_trait]
impl WebhookOutboxRepository for PgWebhookOutboxRepository {
    async fn exhausted(&self, limit: i64) -> AppResult<Vec<FailedWebhook>> {
        let rows = sqlx::query_as::<_, FailedWebhookRow>(
            r#"SELECT id, event_type, aggregate_id, attempt_count, last_error, created_at
               FROM job_webhook_outbox
               WHERE delivered_at IS NULL AND attempt_count >= 12
               ORDER BY created_at DESC
               LIMIT $1"#,
        )
        .bind(limit.clamp(1, 500))
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;
        Ok(rows
            .into_iter()
            .map(|row| FailedWebhook {
                id: row.id,
                event_type: row.event_type,
                aggregate_id: row.aggregate_id,
                attempt_count: row.attempt_count,
                last_error: row.last_error,
                created_at: row.created_at,
            })
            .collect())
    }

    async fn retry(&self, id: Uuid) -> AppResult<bool> {
        let result = sqlx::query(
            r#"UPDATE job_webhook_outbox
               SET attempt_count = 0,
                   next_attempt_at = now(),
                   locked_at = NULL,
                   last_error = NULL
               WHERE id = $1 AND delivered_at IS NULL AND attempt_count >= 12"#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;
        Ok(result.rows_affected() > 0)
    }
}
