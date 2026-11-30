use std::sync::Arc;

use crate::{
    application::{
        api_client::service::ApiClientService,
        application_settings::ApplicationSettingsService,
        auth::service::AuthService,
        ocr::OcrClient,
        processing::outbox::WebhookOutboxService,
        processing::service::ProcessingService,
        tenders::{
            manual_sync::ManualTenderSyncService, queries::TenderQueries,
            sync::TenderSyncHistoryService, workspace::TenderWorkspaceService,
        },
    },
    config::Config,
    domain::rbac::repository::{PermissionRepository, RoleRepository},
    domain::tenders::repository::TenderSyncRepository,
    infrastructure::http::ratelimit::RateLimiter,
};

pub struct AppState {
    pub config: Config,
    pub processing: Arc<ProcessingService>,
    pub auth: Arc<AuthService>,
    pub roles: Arc<dyn RoleRepository>,
    pub permissions: Arc<dyn PermissionRepository>,
    pub api_clients: Arc<ApiClientService>,
    pub application_settings: Option<Arc<ApplicationSettingsService>>,
    /// Per-IP throttle for the authentication endpoints.
    pub auth_limiter: RateLimiter,
    /// Per-IP throttle for every other `/api` route. `None` disables it
    /// (`API_RATE_LIMIT=off`) — e.g. when a trusted proxy already limits.
    pub api_limiter: Option<RateLimiter>,
    /// The Postgres pool, when persistence is enabled. Used by the readiness
    /// probe (`GET /health/ready`); `None` in the in-memory configuration.
    pub db_pool: Option<sqlx::PgPool>,
    pub tender_sync: Option<Arc<dyn TenderSyncRepository>>,
    pub tender_sync_history: Option<Arc<TenderSyncHistoryService>>,
    pub manual_tender_sync: Option<Arc<ManualTenderSyncService>>,
    pub tender_sources: Vec<Arc<dyn crate::application::tenders::providers::TenderSourceAdapter>>,
    pub tender_workspace: Option<Arc<TenderWorkspaceService>>,
    pub tender_queries: Option<Arc<TenderQueries>>,
    pub webhook_outbox: Option<Arc<WebhookOutboxService>>,
    /// Vision-LLM OCR (`POST /api/ocr`). `None` when `OCR_LLM_API_KEY` is
    /// unset — the route then answers 503 instead of half-working.
    pub ocr: Option<OcrClient>,
}
