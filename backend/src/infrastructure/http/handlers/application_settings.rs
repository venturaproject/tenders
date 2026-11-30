use std::sync::Arc;

use axum::{Json, extract::State};

use crate::{
    application::application_settings::ApplicationSettings,
    errors::{AppError, AppResult},
    infrastructure::http::middleware::session::AdminUser,
    state::AppState,
};

pub async fn load(state: &AppState) -> AppResult<ApplicationSettings> {
    match &state.application_settings {
        Some(service) => service.load().await,
        None => Ok(ApplicationSettings::default()),
    }
}

pub async fn show(
    _admin: AdminUser,
    State(state): State<Arc<AppState>>,
) -> AppResult<Json<ApplicationSettings>> {
    Ok(Json(load(&state).await?))
}

pub async fn update(
    _admin: AdminUser,
    State(state): State<Arc<AppState>>,
    Json(settings): Json<ApplicationSettings>,
) -> AppResult<Json<ApplicationSettings>> {
    let service = state.application_settings.as_ref().ok_or_else(|| {
        AppError::Internal(anyhow::anyhow!(
            "Application settings require database persistence"
        ))
    })?;
    Ok(Json(service.update(settings).await?))
}
