use axum::{Json, extract::State, http::StatusCode};
use serde_json::{Value, json};
use std::sync::Arc;

use crate::{infrastructure::http::handlers::application_settings, state::AppState};

/// GET /api/v1/config — public runtime config the SPA loads at boot.
pub async fn config(State(state): State<Arc<AppState>>) -> Json<Value> {
    let settings = application_settings::load(&state).await.unwrap_or_default();
    Json(json!({
        "app_name": state.config.app_name,
        "tender_default_period": settings.tender_default_period,
        "tender_default_max_amount": settings.tender_default_max_amount,
    }))
}

/// GET /api/v1/csrf/ — the frontend pings this before login. We rely on an
/// opaque `SameSite=Lax` session cookie instead of CSRF tokens, so there is
/// nothing to hand back.
pub async fn csrf() -> StatusCode {
    StatusCode::NO_CONTENT
}
