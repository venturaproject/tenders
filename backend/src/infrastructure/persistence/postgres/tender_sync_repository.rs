use std::sync::Arc;

use async_trait::async_trait;
use sqlx::{FromRow, PgPool};

use crate::{
    application::tenders::manual_sync::{
        ManualSyncJob, ManualSyncJobStatus, ManualSyncQueue, ManualSyncRequester, TenderSyncRunner,
    },
    application::tenders::workspace::{SavedSearchFilters, SavedTenderSearch, matches_new_tender},
    application::tenders::{providers::TenderSourceAdapter, sync::sync_once},
    domain::tenders::{
        entities::Tender,
        repository::{TenderSyncRepository, TenderSyncRun},
    },
    errors::{AppError, AppResult},
};

const TENDER_SYNC_ADVISORY_LOCK: i64 = 0x0054_454e_4445_5253;

/// Coordinate the in-process periodic trigger across API replicas. The
/// session-level lock is held on a dedicated pooled connection for the full
/// sync and is explicitly released on both success and failure.
pub async fn sync_with_advisory_lease(
    pool: &PgPool,
    repository: &dyn TenderSyncRepository,
    sources: &[Arc<dyn TenderSourceAdapter>],
) -> AppResult<Option<usize>> {
    sync_with_advisory_lease_inner(pool, repository, sources, false).await
}

/// Run a user-requested sync immediately, bypassing the hourly cooldown while
/// still sharing the advisory lease with the periodic worker.
pub async fn sync_now_with_advisory_lease(
    pool: &PgPool,
    repository: &dyn TenderSyncRepository,
    sources: &[Arc<dyn TenderSourceAdapter>],
) -> AppResult<Option<usize>> {
    sync_with_advisory_lease_inner(pool, repository, sources, true).await
}

async fn sync_with_advisory_lease_inner(
    pool: &PgPool,
    repository: &dyn TenderSyncRepository,
    sources: &[Arc<dyn TenderSourceAdapter>],
    force: bool,
) -> AppResult<Option<usize>> {
    let mut connection = pool.acquire().await.map_err(anyhow::Error::from)?;
    // If this task is cancelled while syncing, discard the session so Postgres
    // releases its session-level advisory lock instead of returning a locked
    // connection to the pool.
    connection.close_on_drop();
    let acquired: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1)")
        .bind(TENDER_SYNC_ADVISORY_LOCK)
        .fetch_one(&mut *connection)
        .await
        .map_err(anyhow::Error::from)?;
    if !acquired {
        return Ok(None);
    }

    repository
        .fail_interrupted_runs()
        .await
        .map_err(|error| AppError::Internal(anyhow::anyhow!(error)))?;
    if !force
        && repository
            .recent_runs(1)
            .await
            .map_err(|error| AppError::Internal(anyhow::anyhow!(error)))?
            .first()
            .is_some_and(|run| {
                run.status == "success"
                    && run.finished_at.is_some_and(|finished_at| {
                        chrono::Utc::now() - finished_at < chrono::Duration::hours(1)
                    })
            })
    {
        tracing::debug!("skipping tender sync; a successful run completed within the last hour");
        return Ok(None);
    }

    let result = sync_once(repository, sources).await;
    let unlocked: bool = sqlx::query_scalar("SELECT pg_advisory_unlock($1)")
        .bind(TENDER_SYNC_ADVISORY_LOCK)
        .fetch_one(&mut *connection)
        .await
        .map_err(anyhow::Error::from)?;
    if !unlocked {
        tracing::error!("tender sync advisory lease was not held at release");
    }
    result.map(Some).map_err(AppError::Internal)
}

pub struct PgTenderSyncRepository {
    pool: PgPool,
}

impl PgTenderSyncRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(FromRow)]
struct SyncRunRow {
    id: i64,
    started_at: chrono::DateTime<chrono::Utc>,
    finished_at: Option<chrono::DateTime<chrono::Utc>>,
    status: String,
    tenders_processed: i32,
    error: Option<String>,
}

#[derive(FromRow)]
struct ActiveAlertSearchRow {
    id: uuid::Uuid,
    user_id: uuid::Uuid,
    name: String,
    filters: serde_json::Value,
    alerts_enabled: bool,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

#[async_trait]
impl TenderSyncRepository for PgTenderSyncRepository {
    async fn start_run(&self) -> AppResult<i64> {
        Ok(sqlx::query_scalar(
            "INSERT INTO tender_sync_runs (status) VALUES ('running') RETURNING id",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(anyhow::Error::from)?)
    }

    async fn fail_interrupted_runs(&self) -> AppResult<usize> {
        let result = sqlx::query(
            r#"UPDATE tender_sync_runs
               SET status = 'failed',
                   error = 'Interrupted by API restart or worker termination',
                   finished_at = COALESCE(finished_at, now())
               WHERE status = 'running'"#,
        )
        .execute(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;
        Ok(result.rows_affected() as usize)
    }

    async fn import_batch(&self, tenders: &[Tender]) -> AppResult<usize> {
        let mut transaction = self.pool.begin().await.map_err(anyhow::Error::from)?;
        let active_search_rows = sqlx::query_as::<_, ActiveAlertSearchRow>(
            r#"SELECT id, user_id, name, filters, alerts_enabled, created_at, updated_at
               FROM tender_saved_searches WHERE alerts_enabled = TRUE"#,
        )
        .fetch_all(&mut *transaction)
        .await
        .map_err(anyhow::Error::from)?;
        let active_searches = active_search_rows
            .into_iter()
            .map(|row| {
                let filters = serde_json::from_value::<SavedSearchFilters>(row.filters)
                    .map_err(anyhow::Error::from)?;
                Ok((
                    row.user_id,
                    SavedTenderSearch {
                        id: row.id,
                        name: row.name,
                        filters,
                        alerts_enabled: row.alerts_enabled,
                        created_at: row.created_at,
                        updated_at: row.updated_at,
                    },
                ))
            })
            .collect::<Result<Vec<_>, anyhow::Error>>()?;
        for tender in tenders {
            let data = serde_json::to_value(tender).map_err(anyhow::Error::from)?;
            let dates = serde_json::to_value(&tender.call_publication_dates)
                .map_err(anyhow::Error::from)?;
            let inserted = sqlx::query_scalar::<_, bool>(
                r#"
                INSERT INTO tenders (source_id, source_key, source, expediente, published_dates, amount_ex_vat, data)
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                ON CONFLICT (source_key) DO UPDATE SET
                    source = EXCLUDED.source,
                    expediente = EXCLUDED.expediente,
                    published_dates = EXCLUDED.published_dates,
                    amount_ex_vat = EXCLUDED.amount_ex_vat,
                    data = EXCLUDED.data,
                    synced_at = now()
                RETURNING (xmax = 0)
                "#,
            )
            .bind(&tender.source_id)
            .bind(tender.identity_key())
            .bind(&tender.source)
            .bind(&tender.expediente)
            .bind(dates)
            .bind(tender.amount_without_vat_eur)
            .bind(data)
            .fetch_one(&mut *transaction)
            .await
            .map_err(anyhow::Error::from)?;
            if inserted {
                for (user_id, search) in &active_searches {
                    if matches_new_tender(search, tender) {
                        insert_notification(&mut transaction, *user_id, search, tender).await?;
                    }
                }
            }
        }
        transaction.commit().await.map_err(anyhow::Error::from)?;
        Ok(tenders.len())
    }

    async fn finish_run(&self, id: i64, processed: usize) -> AppResult<()> {
        sqlx::query(
            "UPDATE tender_sync_runs SET status = 'success', tenders_processed = $2, finished_at = now() WHERE id = $1",
        )
        .bind(id)
        .bind(processed.min(i32::MAX as usize) as i32)
        .execute(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;
        Ok(())
    }

    async fn fail_run(&self, id: i64, message: &str) -> AppResult<()> {
        sqlx::query(
            "UPDATE tender_sync_runs SET status = 'failed', error = $2, finished_at = now() WHERE id = $1",
        )
        .bind(id)
        .bind(message)
        .execute(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;
        Ok(())
    }

    async fn recent_runs(&self, limit: i64) -> AppResult<Vec<TenderSyncRun>> {
        let rows = sqlx::query_as::<_, SyncRunRow>(
            r#"
            SELECT id, started_at, finished_at, status, tenders_processed, error
            FROM tender_sync_runs
            ORDER BY started_at DESC
            LIMIT $1
            "#,
        )
        .bind(limit.clamp(1, 500))
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;
        Ok(rows
            .into_iter()
            .map(|row| TenderSyncRun {
                id: row.id,
                started_at: row.started_at,
                finished_at: row.finished_at,
                status: row.status,
                tenders_processed: row.tenders_processed,
                error: row.error,
            })
            .collect())
    }
}

#[async_trait]
impl ManualSyncQueue for PgTenderSyncRepository {
    async fn enqueue(&self, requester: ManualSyncRequester) -> AppResult<uuid::Uuid> {
        let (user_id, api_client_id) = requester_columns(requester);
        let mut transaction = self.pool.begin().await.map_err(anyhow::Error::from)?;
        let lock_key = match requester {
            ManualSyncRequester::User(id) => format!("tender-sync:user:{id}"),
            ManualSyncRequester::ApiClient(id) => format!("tender-sync:client:{id}"),
        };
        // Serialize requests from the same actor across API replicas. This
        // deduplicates active requests without imposing a migration-time unique
        // index over any legacy queued jobs.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(lock_key)
            .execute(&mut *transaction)
            .await
            .map_err(anyhow::Error::from)?;
        let existing = match requester {
            ManualSyncRequester::User(user_id) => {
                sqlx::query_scalar::<_, uuid::Uuid>(
                    "SELECT id FROM manual_tender_sync_jobs WHERE user_id = $1 AND status IN ('queued', 'running') ORDER BY requested_at LIMIT 1",
                )
                .bind(user_id)
                .fetch_optional(&mut *transaction)
                .await
            }
            ManualSyncRequester::ApiClient(client_id) => {
                sqlx::query_scalar::<_, uuid::Uuid>(
                    "SELECT id FROM manual_tender_sync_jobs WHERE api_client_id = $1 AND status IN ('queued', 'running') ORDER BY requested_at LIMIT 1",
                )
                .bind(client_id)
                .fetch_optional(&mut *transaction)
                .await
            }
        }
        .map_err(anyhow::Error::from)?;
        if let Some(id) = existing {
            transaction.commit().await.map_err(anyhow::Error::from)?;
            return Ok(id);
        }

        let id = uuid::Uuid::new_v4();
        sqlx::query(
            r#"INSERT INTO manual_tender_sync_jobs (id, user_id, api_client_id, status)
               VALUES ($1, $2, $3, 'queued')"#,
        )
        .bind(id)
        .bind(user_id)
        .bind(api_client_id)
        .execute(&mut *transaction)
        .await
        .map_err(anyhow::Error::from)?;
        transaction.commit().await.map_err(anyhow::Error::from)?;
        Ok(id)
    }

    async fn find_for_requester(
        &self,
        id: uuid::Uuid,
        requester: ManualSyncRequester,
    ) -> AppResult<Option<ManualSyncJobStatus>> {
        let row = match requester {
            ManualSyncRequester::User(user_id) => {
                sqlx::query_as::<_, ManualSyncJobStatusRow>(
                    r#"SELECT id, status, requested_at, started_at, finished_at,
                              tenders_processed, error
                       FROM manual_tender_sync_jobs WHERE id = $1 AND user_id = $2"#,
                )
                .bind(id)
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await
            }
            ManualSyncRequester::ApiClient(client_id) => {
                sqlx::query_as::<_, ManualSyncJobStatusRow>(
                    r#"SELECT id, status, requested_at, started_at, finished_at,
                              tenders_processed, NULL::text AS error
                       FROM manual_tender_sync_jobs WHERE id = $1 AND api_client_id = $2"#,
                )
                .bind(id)
                .bind(client_id)
                .fetch_optional(&self.pool)
                .await
            }
        }
        .map_err(anyhow::Error::from)?;
        Ok(row.map(Into::into))
    }

    async fn claim_next(&self) -> AppResult<Option<ManualSyncJob>> {
        let mut transaction = self.pool.begin().await.map_err(anyhow::Error::from)?;
        // Recover abandoned work after a worker/process crash. The advisory
        // lease still prevents two feed imports from running concurrently.
        sqlx::query(
            r#"UPDATE manual_tender_sync_jobs
               SET status = 'queued', started_at = NULL
               WHERE status = 'running' AND started_at < now() - interval '15 minutes'"#,
        )
        .execute(&mut *transaction)
        .await
        .map_err(anyhow::Error::from)?;
        let job = sqlx::query_scalar::<_, uuid::Uuid>(
            r#"SELECT id FROM manual_tender_sync_jobs
               WHERE status = 'queued'
               ORDER BY requested_at
               LIMIT 1
               FOR UPDATE SKIP LOCKED"#,
        )
        .fetch_optional(&mut *transaction)
        .await
        .map_err(anyhow::Error::from)?;
        let Some(id) = job else {
            transaction.commit().await.map_err(anyhow::Error::from)?;
            return Ok(None);
        };
        sqlx::query(
            "UPDATE manual_tender_sync_jobs SET status = 'running', started_at = now() WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *transaction)
        .await
        .map_err(anyhow::Error::from)?;
        transaction.commit().await.map_err(anyhow::Error::from)?;
        Ok(Some(ManualSyncJob { id }))
    }

    async fn retry(&self, id: uuid::Uuid) -> AppResult<()> {
        sqlx::query(
            "UPDATE manual_tender_sync_jobs SET status = 'queued', started_at = NULL WHERE id = $1",
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;
        Ok(())
    }

    async fn complete(&self, id: uuid::Uuid, result: Result<usize, String>) -> AppResult<()> {
        let (status, count, error, color) = match result {
            Ok(count) => (
                "success",
                Some(count.min(i32::MAX as usize) as i32),
                None,
                "success",
            ),
            Err(error) => ("failed", None, Some(error), "error"),
        };
        let mut transaction = self.pool.begin().await.map_err(anyhow::Error::from)?;
        let user_id = sqlx::query_scalar::<_, Option<uuid::Uuid>>(
            r#"UPDATE manual_tender_sync_jobs
               SET status = $2, finished_at = now(), tenders_processed = $3, error = $4
               WHERE id = $1
               RETURNING user_id"#,
        )
        .bind(id)
        .bind(status)
        .bind(count)
        .bind(error)
        .fetch_one(&mut *transaction)
        .await
        .map_err(anyhow::Error::from)?;
        if let Some(user_id) = user_id {
            let data = serde_json::json!({
                "kind": "tender_sync",
                "status": status,
                "tenders_processed": count,
            });
            sqlx::query(
                r#"INSERT INTO tender_notifications
                   (id, user_id, title, message, type_color, notification_data)
                   VALUES ($1, $2, 'Tender synchronization', 'Manual tender synchronization finished', $3, $4)"#,
            )
            .bind(uuid::Uuid::new_v4())
            .bind(user_id)
            .bind(color)
            .bind(data)
            .execute(&mut *transaction)
            .await
            .map_err(anyhow::Error::from)?;
        }
        transaction.commit().await.map_err(anyhow::Error::from)?;
        Ok(())
    }
}

#[derive(FromRow)]
struct ManualSyncJobStatusRow {
    id: uuid::Uuid,
    status: String,
    requested_at: chrono::DateTime<chrono::Utc>,
    started_at: Option<chrono::DateTime<chrono::Utc>>,
    finished_at: Option<chrono::DateTime<chrono::Utc>>,
    tenders_processed: Option<i32>,
    error: Option<String>,
}

impl From<ManualSyncJobStatusRow> for ManualSyncJobStatus {
    fn from(row: ManualSyncJobStatusRow) -> Self {
        Self {
            id: row.id,
            status: row.status,
            requested_at: row.requested_at,
            started_at: row.started_at,
            finished_at: row.finished_at,
            tenders_processed: row.tenders_processed,
            error: row.error,
        }
    }
}

fn requester_columns(requester: ManualSyncRequester) -> (Option<uuid::Uuid>, Option<uuid::Uuid>) {
    match requester {
        ManualSyncRequester::User(id) => (Some(id), None),
        ManualSyncRequester::ApiClient(id) => (None, Some(id)),
    }
}

#[async_trait]
impl TenderSyncRunner for PgTenderSyncRepository {
    async fn run(&self, sources: &[Arc<dyn TenderSourceAdapter>]) -> AppResult<Option<usize>> {
        sync_now_with_advisory_lease(&self.pool, self, sources).await
    }
}

async fn insert_notification(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: uuid::Uuid,
    search: &SavedTenderSearch,
    tender: &Tender,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO tender_notifications
            (id, user_id, saved_search_id, tender_source_id, title, message, detail_url, type_color, notification_data)
        VALUES ($1, $2, $3, $4, $5, $6, $7, 'info', $8)
        ON CONFLICT (saved_search_id, tender_source_id) DO NOTHING
        "#,
    )
    .bind(uuid::Uuid::new_v4())
    .bind(user_id)
    .bind(search.id)
    .bind(tender.identity_key())
    .bind(
        tender
            .title
            .as_deref()
            .filter(|title| !title.is_empty())
            .unwrap_or("New tender"),
    )
    .bind(format!(
        "{}{}",
        search.name,
        tender
            .contracting_authority
            .as_deref()
            .filter(|authority| !authority.is_empty())
            .map(|authority| format!(" · {authority}"))
            .unwrap_or_default()
    ))
    .bind(&tender.detail_url)
    .bind(serde_json::json!({
        "kind": "tender_match",
        "saved_search_name": search.name,
        "contracting_authority": tender.contracting_authority,
    }))
    .execute(&mut **transaction)
    .await
    .map_err(anyhow::Error::from)?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::application::tenders::queries::{TenderReadRepository, TenderSearchQuery};

    #[test]
    fn manual_sync_requesters_keep_user_and_client_identities_distinct() {
        let user_id = uuid::Uuid::new_v4();
        let client_id = uuid::Uuid::new_v4();
        assert_eq!(
            requester_columns(ManualSyncRequester::User(user_id)),
            (Some(user_id), None)
        );
        assert_eq!(
            requester_columns(ManualSyncRequester::ApiClient(client_id)),
            (None, Some(client_id))
        );
    }

    #[tokio::test]
    async fn periodic_sync_skips_when_another_replica_holds_the_lease() {
        let Ok(database_url) = std::env::var("DATABASE_URL") else {
            return;
        };
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(2)
            .connect(&database_url)
            .await
            .unwrap();
        let mut holder = pool.acquire().await.unwrap();
        let acquired: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1)")
            .bind(TENDER_SYNC_ADVISORY_LOCK)
            .fetch_one(&mut *holder)
            .await
            .unwrap();
        if !acquired {
            // Another API replica may already own the production lease.
            let result =
                sync_with_advisory_lease(&pool, &PgTenderSyncRepository::new(pool.clone()), &[])
                    .await
                    .unwrap();
            assert_eq!(result, None);
            return;
        }

        let repository = PgTenderSyncRepository::new(pool.clone());
        let result = sync_with_advisory_lease(&pool, &repository, &[])
            .await
            .unwrap();
        sqlx::query_scalar::<_, bool>("SELECT pg_advisory_unlock($1)")
            .bind(TENDER_SYNC_ADVISORY_LOCK)
            .fetch_one(&mut *holder)
            .await
            .unwrap();

        assert_eq!(result, None);
    }

    #[tokio::test]
    async fn postgres_keeps_identical_upstream_ids_from_different_sources() {
        let Ok(database_url) = std::env::var("DATABASE_URL") else {
            return;
        };
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&database_url)
            .await
            .unwrap();
        let source_id = format!("contract-test-{}", uuid::Uuid::new_v4());
        let repository = PgTenderSyncRepository::new(pool.clone());
        let tenders = ["provider-a", "provider-b"]
            .into_iter()
            .map(|source| Tender {
                source_id: source_id.clone(),
                source: source.into(),
                source_name: source.into(),
                ..Tender::default()
            })
            .collect::<Vec<_>>();

        repository.import_batch(&tenders).await.unwrap();
        let read_repository =
            crate::infrastructure::persistence::postgres::tender_read_repository::PgTenderReadRepository::new(
                pool.clone(),
            );
        let page = read_repository
            .search(&TenderSearchQuery {
                published_on: None,
                published_from: None,
                published_to: None,
                max_amount: None,
                q: None,
                include_total: true,
                limit: 10,
                offset: 0,
            })
            .await
            .unwrap();
        let selected_keys = page
            .items
            .iter()
            .filter(|item| item.tender.source_id == source_id)
            .map(|item| item.tender_key.clone())
            .collect::<Vec<_>>();
        let exported = read_repository
            .selected_for_export(&selected_keys)
            .await
            .unwrap();
        assert_eq!(selected_keys.len(), 2);
        assert_eq!(exported.len(), 2);
        assert!(
            exported
                .iter()
                .all(|item| item.tender.source_id == source_id)
        );

        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM tenders WHERE source_id = $1")
            .bind(&source_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM tenders WHERE source_id = $1")
            .bind(&source_id)
            .execute(&pool)
            .await
            .unwrap();

        assert_eq!(count, 2);
    }
}
