//! Shared authorization for managed external API clients.

use crate::{
    errors::{AppError, AppResult},
    infrastructure::http::middleware::api_key::ApiPrincipal,
    state::AppState,
};

/// Enforce the requested scope and client rate limit when the caller is an
/// OAuth API client. Session users and trusted service keys retain their
/// existing authentication policy.
pub async fn authorize(
    state: &AppState,
    principal: &ApiPrincipal,
    scope: &str,
    is_write: bool,
) -> AppResult<()> {
    if let Some(client_id) = principal.client_id() {
        state
            .api_clients
            .authorize(client_id, scope, is_write)
            .await?;
    }
    Ok(())
}

/// External data APIs are exclusively for managed OAuth clients. Do not let
/// browser sessions or broad service/user API keys bypass the endpoint scope.
pub async fn authorize_oauth_client(
    state: &AppState,
    principal: &ApiPrincipal,
    scope: &str,
) -> AppResult<()> {
    let ApiPrincipal::Client { id, .. } = principal else {
        return Err(AppError::Forbidden);
    };

    state.api_clients.authorize(*id, scope, false).await?;
    Ok(())
}
