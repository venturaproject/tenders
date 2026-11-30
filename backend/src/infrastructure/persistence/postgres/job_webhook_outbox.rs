use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    infrastructure::webhooks::HttpJobCompletionNotifier,
};

#[derive(FromRow)]
struct PendingWebhook {
    id: Uuid,
    target_url: String,
    payload: serde_json::Value,
    attempt_count: i32,
}

/// Claim a small batch in a short transaction, then perform network calls
/// outside the transaction. Stale locks are recoverable after process crashes.
pub async fn deliver_pending(
    pool: &PgPool,
    notifier: &HttpJobCompletionNotifier,
) -> AppResult<usize> {
    let mut transaction = pool.begin().await.map_err(internal)?;
    let pending = sqlx::query_as::<_, PendingWebhook>(
        r#"
        WITH due AS (
            SELECT id
            FROM job_webhook_outbox
            WHERE delivered_at IS NULL
              AND attempt_count < 12
              AND next_attempt_at <= now()
              AND (locked_at IS NULL OR locked_at < now() - interval '5 minutes')
            ORDER BY created_at
            FOR UPDATE SKIP LOCKED
            LIMIT 25
        )
        UPDATE job_webhook_outbox event
        SET locked_at = now(), attempt_count = event.attempt_count + 1
        FROM due
        WHERE event.id = due.id
        RETURNING event.id, event.target_url, event.payload, event.attempt_count
        "#,
    )
    .fetch_all(&mut *transaction)
    .await
    .map_err(internal)?;
    transaction.commit().await.map_err(internal)?;
    tracing::debug!(claimed = pending.len(), "claimed webhook outbox events");

    let mut delivered = 0;
    let mut failed = 0;
    for event in pending {
        match notifier
            .deliver_payload(
                event.payload,
                &event.target_url,
                Some(&event.id.to_string()),
            )
            .await
        {
            Ok(()) => {
                sqlx::query(
                    "UPDATE job_webhook_outbox SET delivered_at = now(), locked_at = NULL, last_error = NULL WHERE id = $1",
                )
                .bind(event.id)
                .execute(pool)
                .await
                .map_err(internal)?;
                tracing::info!(
                    event_id = %event.id,
                    attempt = event.attempt_count,
                    "webhook outbox event delivered"
                );
                delivered += 1;
            }
            Err(error) => {
                let retry_seconds = (2_i64.pow(event.attempt_count.clamp(1, 10) as u32)).min(3600);
                sqlx::query(
                    r#"UPDATE job_webhook_outbox
                       SET locked_at = NULL,
                           last_error = $2,
                           next_attempt_at = CASE
                               WHEN attempt_count >= 12 THEN NULL
                               ELSE now() + make_interval(secs => $3)
                           END
                       WHERE id = $1"#,
                )
                .bind(event.id)
                .bind(&error)
                .bind(retry_seconds as i32)
                .execute(pool)
                .await
                .map_err(internal)?;
                tracing::warn!(
                    event_id = %event.id,
                    attempt = event.attempt_count,
                    exhausted = event.attempt_count >= 12,
                    retry_seconds,
                    %error,
                    "webhook outbox delivery failed"
                );
                failed += 1;
            }
        }
    }
    tracing::info!(delivered, failed, "webhook outbox relay batch completed");
    Ok(delivered)
}

fn internal(error: sqlx::Error) -> AppError {
    AppError::Internal(anyhow::Error::from(error))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicU16, Ordering},
    };

    use axum::{
        Router,
        extract::State,
        http::{HeaderMap, StatusCode},
        routing::post,
    };

    use super::*;

    static RELAY_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    #[derive(Clone, Default)]
    struct Capture(Arc<std::sync::Mutex<Vec<String>>>);

    async fn receive(State(capture): State<Capture>, headers: HeaderMap) -> StatusCode {
        if let Some(key) = headers
            .get("idempotency-key")
            .and_then(|value| value.to_str().ok())
        {
            capture.0.lock().unwrap().push(key.to_owned());
        }
        StatusCode::OK
    }

    async fn database() -> Option<PgPool> {
        let database_url = std::env::var("DATABASE_URL").ok()?;
        PgPool::connect(&database_url).await.ok()
    }

    #[tokio::test]
    async fn relay_delivers_pending_event_with_idempotency_key_and_marks_it_delivered() {
        let _guard = RELAY_TEST_LOCK.lock().await;
        let Some(pool) = database().await else {
            return;
        };
        let capture = Capture::default();
        let app = Router::new()
            .route("/webhook", post(receive))
            .with_state(capture.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let event_id = Uuid::new_v4();
        let aggregate_id = Uuid::new_v4();
        sqlx::query(
            r#"INSERT INTO job_webhook_outbox
               (id, event_type, aggregate_id, target_url, payload, attempt_count, next_attempt_at)
               VALUES ($1, 'job.completed', $2, $3, '{"event":"job.completed"}', 0, now())"#,
        )
        .bind(event_id)
        .bind(aggregate_id)
        .bind(format!("http://{address}/webhook"))
        .execute(&pool)
        .await
        .unwrap();

        let notifier = HttpJobCompletionNotifier::new(None, None, false);
        let delivered = deliver_pending(&pool, &notifier).await.unwrap();
        let state: (Option<chrono::DateTime<chrono::Utc>>, i32) = sqlx::query_as(
            "SELECT delivered_at, attempt_count FROM job_webhook_outbox WHERE id = $1",
        )
        .bind(event_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query("DELETE FROM job_webhook_outbox WHERE id = $1")
            .bind(event_id)
            .execute(&pool)
            .await
            .unwrap();
        server.abort();

        assert_eq!(delivered, 1);
        assert!(state.0.is_some());
        assert_eq!(state.1, 1);
        assert_eq!(
            capture.0.lock().unwrap().as_slice(),
            &[event_id.to_string()]
        );
    }

    #[tokio::test]
    async fn relay_failure_schedules_bounded_retry_and_records_error() {
        let _guard = RELAY_TEST_LOCK.lock().await;
        let Some(pool) = database().await else {
            return;
        };
        let status = Arc::new(AtomicU16::new(StatusCode::SERVICE_UNAVAILABLE.as_u16()));
        let app = Router::new()
            .route(
                "/webhook",
                post(|State(status): State<Arc<AtomicU16>>| async move {
                    StatusCode::from_u16(status.load(Ordering::SeqCst))
                        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
                }),
            )
            .with_state(status.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let event_id = Uuid::new_v4();
        let aggregate_id = Uuid::new_v4();
        sqlx::query(
            r#"INSERT INTO job_webhook_outbox
               (id, event_type, aggregate_id, target_url, payload, attempt_count, next_attempt_at)
               VALUES ($1, 'job.completed', $2, $3, '{"event":"job.completed"}', 11, now())"#,
        )
        .bind(event_id)
        .bind(aggregate_id)
        .bind(format!("http://{address}/webhook"))
        .execute(&pool)
        .await
        .unwrap();

        let notifier = HttpJobCompletionNotifier::new(None, None, false);
        let delivered = deliver_pending(&pool, &notifier).await.unwrap();
        let state: (i32, Option<String>, Option<chrono::DateTime<chrono::Utc>>) =
            sqlx::query_as("SELECT attempt_count, last_error, next_attempt_at FROM job_webhook_outbox WHERE id = $1")
                .bind(event_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        let repository = crate::infrastructure::persistence::postgres::webhook_outbox_repository::PgWebhookOutboxRepository::new(pool.clone());
        let listed = crate::application::processing::outbox::WebhookOutboxRepository::exhausted(
            &repository,
            20,
        )
        .await
        .unwrap();
        crate::application::processing::outbox::WebhookOutboxRepository::retry(
            &repository,
            event_id,
        )
        .await
        .unwrap();
        let replay_state: (i32, Option<chrono::DateTime<chrono::Utc>>) = sqlx::query_as(
            "SELECT attempt_count, next_attempt_at FROM job_webhook_outbox WHERE id = $1",
        )
        .bind(event_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query("DELETE FROM job_webhook_outbox WHERE id = $1")
            .bind(event_id)
            .execute(&pool)
            .await
            .unwrap();
        status.store(StatusCode::OK.as_u16(), Ordering::SeqCst);
        server.abort();

        assert_eq!(delivered, 0);
        assert_eq!(state.0, 12);
        assert!(
            state
                .1
                .as_deref()
                .is_some_and(|error| error.contains("503"))
        );
        assert!(state.2.is_none());
        assert!(listed.iter().any(|event| event.id == event_id));
        assert_eq!(replay_state.0, 0);
        assert!(replay_state.1.is_some());
    }
}
