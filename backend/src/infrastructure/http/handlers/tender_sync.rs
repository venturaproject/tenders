use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use crate::{
    application::tenders::manual_sync::ManualSyncRequester,
    domain::auth::entities::Role,
    errors::{AppError, AppResult},
    infrastructure::http::middleware::api_key::ApiPrincipal,
    infrastructure::http::middleware::session::AdminUser,
    state::AppState,
};

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct ManualSyncAcceptedResponse {
    status: &'static str,
    id: Uuid,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct ManualSyncJobResponse {
    id: Uuid,
    status: String,
    requested_at: chrono::DateTime<chrono::Utc>,
    started_at: Option<chrono::DateTime<chrono::Utc>>,
    finished_at: Option<chrono::DateTime<chrono::Utc>>,
    tenders_processed: Option<i32>,
    error: Option<String>,
}

/// GET /api/v1/tender-sync — recent PLACSP synchronization runs (admin only).
pub async fn list(_admin: AdminUser, State(state): State<Arc<AppState>>) -> AppResult<Json<Value>> {
    let history = state
        .tender_sync_history
        .as_ref()
        .ok_or_else(|| AppError::ServiceUnavailable("Tender synchronization unavailable".into()))?;
    let items: Vec<Value> = history
        .recent(200)
        .await?
        .into_iter()
        .map(|run| {
            serde_json::json!({
                "id": run.id,
                "started_at": run.started_at,
                "finished_at": run.finished_at,
                "status": run.status,
                "tenders_processed": run.tenders_processed,
                "error": run.error,
            })
        })
        .collect();
    Ok(Json(serde_json::json!({ "items": items })))
}

/// POST /api/v1/tender-sync/run — enqueue an immediate sync.
#[utoipa::path(
    post,
    path = "/api/v1/tender-sync/run",
    tag = "tenders",
    responses(
        (status = 202, description = "Synchronization accepted and queued", body = ManualSyncAcceptedResponse),
        (status = 401, description = "Missing or invalid bearer token"),
        (status = 403, description = "Token lacks tenders:sync scope"),
        (status = 429, description = "Client rate limit exceeded"),
        (status = 503, description = "Tender synchronization unavailable"),
    ),
    security(("bearer" = []))
)]
pub(crate) async fn run(
    State(state): State<Arc<AppState>>,
    principal: ApiPrincipal,
) -> AppResult<(StatusCode, Json<ManualSyncAcceptedResponse>)> {
    let requester = match principal {
        ApiPrincipal::Session(user) if user.role == Role::Admin => {
            ManualSyncRequester::User(user.id)
        }
        ApiPrincipal::Client { id, .. } => {
            // This command has no page-processing quota, but still records
            // usage and enforces the client's rate limit and dedicated scope.
            state
                .api_clients
                .authorize(id, "tenders:sync", false)
                .await?;
            ManualSyncRequester::ApiClient(id)
        }
        _ => return Err(AppError::Forbidden),
    };
    let service = state
        .manual_tender_sync
        .as_ref()
        .ok_or_else(|| AppError::ServiceUnavailable("Tender synchronization unavailable".into()))?;
    let id = service.enqueue(requester).await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(ManualSyncAcceptedResponse {
            status: "accepted",
            id,
        }),
    ))
}

/// GET /api/v1/tender-sync/jobs/:id — status for the requesting actor.
#[utoipa::path(
    get,
    path = "/api/v1/tender-sync/jobs/{id}",
    tag = "tenders",
    params(("id" = Uuid, Path, description = "Synchronization job ID returned by the enqueue endpoint")),
    responses(
        (status = 200, description = "Status of a job owned by this requester", body = ManualSyncJobResponse),
        (status = 401, description = "Missing or invalid bearer token"),
        (status = 403, description = "Token lacks tenders:sync scope"),
        (status = 404, description = "Job not found for this requester"),
    ),
    security(("bearer" = []))
)]
pub(crate) async fn job_status(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    principal: ApiPrincipal,
) -> AppResult<Json<ManualSyncJobResponse>> {
    let requester = match principal {
        ApiPrincipal::Session(user) if user.role == Role::Admin => {
            ManualSyncRequester::User(user.id)
        }
        ApiPrincipal::Client { id, .. } => {
            state
                .api_clients
                .authorize(id, "tenders:sync", false)
                .await?;
            ManualSyncRequester::ApiClient(id)
        }
        _ => return Err(AppError::Forbidden),
    };
    let service = state
        .manual_tender_sync
        .as_ref()
        .ok_or_else(|| AppError::ServiceUnavailable("Tender synchronization unavailable".into()))?;
    let job = service
        .find_for_requester(id, requester)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Tender sync job {id}")))?;
    Ok(Json(ManualSyncJobResponse {
        id: job.id,
        status: job.status,
        requested_at: job.requested_at,
        started_at: job.started_at,
        finished_at: job.finished_at,
        tenders_processed: job.tenders_processed,
        error: job.error,
    }))
}
