use std::sync::Arc;

use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    application::tenders::queries::{TenderOverview, TenderSearchQuery},
    infrastructure::http::middleware::session::SessionUser,
    state::AppState,
};

#[derive(Deserialize)]
pub struct TenderSearch {
    pub published_on: Option<String>,
    pub published_from: Option<String>,
    pub published_to: Option<String>,
    pub max_amount: Option<f64>,
    pub q: Option<String>,
    pub include_total: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub async fn overview(
    State(state): State<Arc<AppState>>,
    SessionUser(_user): SessionUser,
) -> Result<Json<TenderOverview>, StatusCode> {
    let queries = state
        .tender_queries
        .as_ref()
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    queries.overview().await.map(Json).map_err(|error| {
        tracing::error!(%error, "failed to load tender dashboard overview");
        StatusCode::INTERNAL_SERVER_ERROR
    })
}

pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(search): Query<TenderSearch>,
    SessionUser(_user): SessionUser,
) -> Result<Json<Value>, StatusCode> {
    if search
        .published_on
        .as_deref()
        .is_some_and(|date| chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err())
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    for date in [
        search.published_from.as_deref(),
        search.published_to.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    if let (Some(from), Some(to)) = (&search.published_from, &search.published_to)
        && from > to
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let query = TenderSearchQuery {
        published_on: search.published_on,
        published_from: search.published_from,
        published_to: search.published_to,
        max_amount: search.max_amount,
        q: search.q,
        include_total: search.include_total.unwrap_or(true),
        limit: search.limit.unwrap_or(50).clamp(1, 200),
        offset: search.offset.unwrap_or(0).max(0),
    };
    let queries = state
        .tender_queries
        .as_ref()
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let page = queries.search(&query).await.map_err(|error| {
        tracing::error!(%error, "failed to search tenders");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    Ok(Json(json!({
        "items": page.items,
        "total": page.total,
        "limit": page.limit,
        "offset": page.offset,
        "source": "PLACSP open-data Atom feeds"
    })))
}
