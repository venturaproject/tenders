use std::sync::Arc;

use axum::{Json, extract::State, http::StatusCode};
use serde_json::Value;

use crate::{
    errors::{AppError, AppResult},
    infrastructure::http::middleware::session::AdminUser,
    state::AppState,
};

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

/// POST /api/v1/tender-sync/run — trigger an immediate sync (admin only).
pub async fn run(
    admin: AdminUser,
    State(state): State<Arc<AppState>>,
) -> AppResult<(StatusCode, Json<Value>)> {
    let service = state
        .manual_tender_sync
        .as_ref()
        .ok_or_else(|| AppError::ServiceUnavailable("Tender synchronization unavailable".into()))?;
    let id = service.enqueue(admin.0.id).await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({ "status": "queued", "id": id })),
    ))
}
