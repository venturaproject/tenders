use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    infrastructure::http::middleware::session::AdminUser,
    state::AppState,
};

pub async fn list(_admin: AdminUser, State(state): State<Arc<AppState>>) -> AppResult<Json<Value>> {
    let service = state
        .webhook_outbox
        .as_ref()
        .ok_or_else(|| AppError::ServiceUnavailable("Database unavailable".into()))?;
    let items = service.exhausted().await?;
    Ok(Json(json!({ "items": items })))
}

pub async fn retry(
    _admin: AdminUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let service = state
        .webhook_outbox
        .as_ref()
        .ok_or_else(|| AppError::ServiceUnavailable("Database unavailable".into()))?;
    service.retry(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
