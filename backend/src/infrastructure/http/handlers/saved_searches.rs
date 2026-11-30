use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    application::tenders::workspace::SavedSearchFilters,
    errors::{AppError, AppResult},
    infrastructure::http::middleware::session::SessionUser,
    state::AppState,
};

#[derive(Deserialize)]
pub struct SavedSearchInput {
    name: String,
    filters: SavedSearchFilters,
    #[serde(default = "alerts_enabled_by_default")]
    alerts_enabled: bool,
}

fn alerts_enabled_by_default() -> bool {
    true
}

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
    let items = service(&state)?.saved_searches(user.id).await?;
    Ok(Json(json!({ "items": items })))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    SessionUser(user): SessionUser,
    Json(input): Json<SavedSearchInput>,
) -> AppResult<(StatusCode, Json<Value>)> {
    let item = service(&state)?
        .create_saved_search(user.id, input.name, input.filters, input.alerts_enabled)
        .await?;
    Ok((StatusCode::CREATED, Json(json!({ "item": item }))))
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    SessionUser(user): SessionUser,
    Path(id): Path<Uuid>,
    Json(input): Json<SavedSearchInput>,
) -> AppResult<Json<Value>> {
    let item = service(&state)?
        .update_saved_search(user.id, id, input.name, input.filters, input.alerts_enabled)
        .await?;
    Ok(Json(json!({ "item": item })))
}

pub async fn destroy(
    State(state): State<Arc<AppState>>,
    SessionUser(user): SessionUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    service(&state)?.delete_saved_search(user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
