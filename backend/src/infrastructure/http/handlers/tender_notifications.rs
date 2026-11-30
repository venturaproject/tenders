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
    infrastructure::http::middleware::session::SessionUser,
    state::AppState,
};

fn service(
    state: &AppState,
) -> AppResult<&crate::application::tenders::workspace::TenderWorkspaceService> {
    state
        .tender_workspace
        .as_deref()
        .ok_or_else(|| AppError::ServiceUnavailable("Database unavailable".into()))
}

pub async fn list(
    State(state): State<Arc<AppState>>,
    SessionUser(user): SessionUser,
) -> AppResult<Json<Value>> {
    let (notifications, unread_count) = service(&state)?.notifications(user.id).await?;
    Ok(Json(
        json!({ "notifications": notifications, "unread_count": unread_count }),
    ))
}

pub async fn mark_read(
    State(state): State<Arc<AppState>>,
    SessionUser(user): SessionUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    service(&state)?.mark_notification_read(user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn mark_all_read(
    State(state): State<Arc<AppState>>,
    SessionUser(user): SessionUser,
) -> AppResult<StatusCode> {
    service(&state)?
        .mark_all_notifications_read(user.id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn destroy(
    State(state): State<Arc<AppState>>,
    SessionUser(user): SessionUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    service(&state)?.delete_notification(user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn destroy_all(
    State(state): State<Arc<AppState>>,
    SessionUser(user): SessionUser,
) -> AppResult<StatusCode> {
    service(&state)?.delete_all_notifications(user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}
