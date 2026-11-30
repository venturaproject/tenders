use async_trait::async_trait;
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::{
    application::tenders::workspace::{
        SavedSearchFilters, SavedTenderSearch, TenderNotification, TenderWorkspaceRepository,
    },
    core::errors::{CoreError, CoreResult},
};

pub struct PgTenderWorkspaceRepository {
    pool: PgPool,
}

impl PgTenderWorkspaceRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(FromRow)]
struct SavedTenderSearchRow {
    id: Uuid,
    name: String,
    filters: Value,
    alerts_enabled: bool,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl TryFrom<SavedTenderSearchRow> for SavedTenderSearch {
    type Error = CoreError;

    fn try_from(row: SavedTenderSearchRow) -> Result<Self, Self::Error> {
        let filters = serde_json::from_value::<SavedSearchFilters>(row.filters)
            .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        Ok(Self {
            id: row.id,
            name: row.name,
            filters,
            alerts_enabled: row.alerts_enabled,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

#[derive(FromRow)]
struct TenderNotificationRow {
    id: Uuid,
    title: String,
    message: String,
    detail_url: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
    read_at: Option<chrono::DateTime<chrono::Utc>>,
    type_color: String,
    notification_data: Value,
}

#[async_trait]
impl TenderWorkspaceRepository for PgTenderWorkspaceRepository {
    async fn saved_searches(&self, user_id: Uuid) -> CoreResult<Vec<SavedTenderSearch>> {
        let rows = sqlx::query_as::<_, SavedTenderSearchRow>(
            r#"SELECT id, name, filters, alerts_enabled, created_at, updated_at
               FROM tender_saved_searches WHERE user_id = $1
               ORDER BY created_at DESC"#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn create_saved_search(
        &self,
        user_id: Uuid,
        name: &str,
        filters: SavedSearchFilters,
        alerts_enabled: bool,
    ) -> CoreResult<SavedTenderSearch> {
        let id = Uuid::new_v4();
        let filters = serde_json::to_value(filters)
            .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        let row = sqlx::query_as::<_, SavedTenderSearchRow>(
            r#"INSERT INTO tender_saved_searches (id, user_id, name, filters, alerts_enabled)
            VALUES ($1, $2, $3, $4, $5)
            RETURNING id, name, filters, alerts_enabled, created_at, updated_at"#,
        )
        .bind(id)
        .bind(user_id)
        .bind(name)
        .bind(filters)
        .bind(alerts_enabled)
        .fetch_one(&self.pool)
        .await
        .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        row.try_into()
    }

    async fn update_saved_search(
        &self,
        user_id: Uuid,
        id: Uuid,
        name: &str,
        filters: SavedSearchFilters,
        alerts_enabled: bool,
    ) -> CoreResult<Option<SavedTenderSearch>> {
        let filters = serde_json::to_value(filters)
            .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        let row = sqlx::query_as::<_, SavedTenderSearchRow>(
            r#"UPDATE tender_saved_searches
            SET name = $3, filters = $4, alerts_enabled = $5, updated_at = now()
            WHERE id = $1 AND user_id = $2
            RETURNING id, name, filters, alerts_enabled, created_at, updated_at"#,
        )
        .bind(id)
        .bind(user_id)
        .bind(name)
        .bind(filters)
        .bind(alerts_enabled)
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        row.map(TryInto::try_into).transpose()
    }

    async fn delete_saved_search(&self, user_id: Uuid, id: Uuid) -> CoreResult<bool> {
        let result =
            sqlx::query("DELETE FROM tender_saved_searches WHERE id = $1 AND user_id = $2")
                .bind(id)
                .bind(user_id)
                .execute(&self.pool)
                .await
                .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        Ok(result.rows_affected() > 0)
    }

    async fn notifications(&self, user_id: Uuid) -> CoreResult<(Vec<TenderNotification>, i64)> {
        let rows = sqlx::query_as::<_, TenderNotificationRow>(
            r#"SELECT id, title, message, detail_url, created_at, read_at, type_color, notification_data
               FROM tender_notifications WHERE user_id = $1
               ORDER BY created_at DESC"#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        let notifications = rows
            .into_iter()
            .map(|row| TenderNotification {
                id: row.id,
                title: row.title,
                message: row.message,
                detail_url: row.detail_url,
                created_at: row.created_at,
                read_at: row.read_at,
                type_color: row.type_color,
                notification_data: row.notification_data,
            })
            .collect();
        let unread = sqlx::query_scalar(
            "SELECT COUNT(*) FROM tender_notifications WHERE user_id = $1 AND read_at IS NULL",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        Ok((notifications, unread))
    }

    async fn mark_notification_read(&self, user_id: Uuid, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query("UPDATE tender_notifications SET read_at = COALESCE(read_at, now()) WHERE id = $1 AND user_id = $2")
            .bind(id).bind(user_id).execute(&self.pool).await.map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        Ok(result.rows_affected() > 0)
    }

    async fn mark_all_notifications_read(&self, user_id: Uuid) -> CoreResult<()> {
        sqlx::query("UPDATE tender_notifications SET read_at = now() WHERE user_id = $1 AND read_at IS NULL")
            .bind(user_id).execute(&self.pool).await.map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        Ok(())
    }

    async fn delete_notification(&self, user_id: Uuid, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query("DELETE FROM tender_notifications WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        Ok(result.rows_affected() > 0)
    }

    async fn delete_all_notifications(&self, user_id: Uuid) -> CoreResult<()> {
        sqlx::query("DELETE FROM tender_notifications WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|error| CoreError::Internal(anyhow::Error::from(error)))?;
        Ok(())
    }
}
