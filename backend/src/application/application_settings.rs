use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::core::errors::{CoreError, CoreResult};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ApplicationSettings {
    pub tender_default_period: String,
    pub tender_default_max_amount: f64,
    pub enabled_tender_sources: Vec<String>,
}

impl Default for ApplicationSettings {
    fn default() -> Self {
        Self {
            tender_default_period: "month".into(),
            tender_default_max_amount: 70_000.0,
            enabled_tender_sources: vec!["placsp".into(), "aggregated".into()],
        }
    }
}

#[async_trait]
pub trait ApplicationSettingsRepository: Send + Sync {
    async fn load(&self) -> CoreResult<ApplicationSettings>;
    async fn save(&self, settings: &ApplicationSettings) -> CoreResult<()>;
}

pub struct ApplicationSettingsService {
    repository: Arc<dyn ApplicationSettingsRepository>,
}

impl ApplicationSettingsService {
    pub fn new(repository: Arc<dyn ApplicationSettingsRepository>) -> Self {
        Self { repository }
    }

    pub async fn load(&self) -> CoreResult<ApplicationSettings> {
        self.repository.load().await
    }

    pub async fn update(&self, settings: ApplicationSettings) -> CoreResult<ApplicationSettings> {
        const PERIODS: &[&str] = &["last7", "week", "month", "year", "all"];
        const SOURCES: &[&str] = &["placsp", "aggregated"];
        if !PERIODS.contains(&settings.tender_default_period.as_str())
            || !settings.tender_default_max_amount.is_finite()
            || settings.tender_default_max_amount < 0.0
            || settings
                .enabled_tender_sources
                .iter()
                .any(|source| !SOURCES.contains(&source.as_str()))
        {
            return Err(CoreError::BadRequest("Invalid application settings".into()));
        }
        self.repository.save(&settings).await?;
        Ok(settings)
    }
}
