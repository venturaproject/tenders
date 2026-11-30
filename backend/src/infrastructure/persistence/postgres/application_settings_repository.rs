use sqlx::{PgPool, Row};

use crate::{
    application::application_settings::{ApplicationSettings, ApplicationSettingsRepository},
    core::errors::{CoreError, CoreResult},
};

pub struct PgApplicationSettingsRepository {
    pool: PgPool,
}

impl PgApplicationSettingsRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl ApplicationSettingsRepository for PgApplicationSettingsRepository {
    async fn load(&self) -> CoreResult<ApplicationSettings> {
        let row = sqlx::query(
            "SELECT tender_default_period, tender_default_max_amount, enabled_tender_sources \
             FROM application_settings WHERE id = TRUE",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| CoreError::Internal(error.into()))?;
        let Some(row) = row else {
            return Ok(ApplicationSettings::default());
        };
        let sources: serde_json::Value = row
            .try_get("enabled_tender_sources")
            .map_err(|error| CoreError::Internal(error.into()))?;
        Ok(ApplicationSettings {
            tender_default_period: row
                .try_get("tender_default_period")
                .map_err(|error| CoreError::Internal(error.into()))?,
            tender_default_max_amount: row
                .try_get("tender_default_max_amount")
                .map_err(|error| CoreError::Internal(error.into()))?,
            enabled_tender_sources: serde_json::from_value(sources)
                .map_err(|error| CoreError::Internal(error.into()))?,
        })
    }

    async fn save(&self, settings: &ApplicationSettings) -> CoreResult<()> {
        sqlx::query(
            "INSERT INTO application_settings (id, tender_default_period, tender_default_max_amount, enabled_tender_sources, updated_at) \
             VALUES (TRUE, $1, $2, $3, NOW()) \
             ON CONFLICT (id) DO UPDATE SET tender_default_period = EXCLUDED.tender_default_period, \
             tender_default_max_amount = EXCLUDED.tender_default_max_amount, \
             enabled_tender_sources = EXCLUDED.enabled_tender_sources, updated_at = NOW()",
        )
        .bind(&settings.tender_default_period)
        .bind(settings.tender_default_max_amount)
        .bind(serde_json::json!(settings.enabled_tender_sources))
        .execute(&self.pool)
        .await
        .map_err(|error| CoreError::Internal(error.into()))?;
        Ok(())
    }
}
