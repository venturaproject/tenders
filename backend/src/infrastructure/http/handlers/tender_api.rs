//! Read-only API for external consumers of the tenders stored by this app.

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    application::tenders::queries::{TenderSearchItem, TenderSearchQuery},
    core::errors::{CoreError, CoreResult},
    domain::tenders::entities::{AwardingCriterion, Tender, TenderDocument},
    infrastructure::http::{
        api_authorization::authorize_oauth_client, middleware::api_key::ApiPrincipal,
    },
    state::AppState,
};

/// Stable external representation. Keep this separate from the canonical
/// domain entity so internal model changes do not silently change the API.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct TenderApiResponse {
    pub tender_key: String,
    pub source_id: String,
    pub expediente: Option<String>,
    pub title: Option<String>,
    pub contracting_authority: Option<String>,
    pub detail_url: Option<String>,
    pub summary: Option<String>,
    pub updated_at: Option<String>,
    pub publication_dates: Vec<String>,
    pub call_publication_dates: Vec<String>,
    pub estimated_amount_eur: Option<f64>,
    pub amount_without_vat_eur: Option<f64>,
    pub amount_with_vat_eur: Option<f64>,
    pub submission_deadline: Option<String>,
    pub submission_details: Option<String>,
    pub planned_duration: Option<String>,
    pub planned_start_date: Option<String>,
    pub planned_end_date: Option<String>,
    pub extension_details: Option<String>,
    pub payment_details: Option<String>,
    pub awarding_criteria: Vec<TenderCriterionApiResponse>,
    pub documents: Vec<TenderDocumentApiResponse>,
    pub cpv_codes: Vec<String>,
    pub source: String,
    pub source_name: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct TenderCriterionApiResponse {
    pub description: Option<String>,
    pub kind: Option<String>,
    pub weight: Option<f64>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct TenderDocumentApiResponse {
    pub name: Option<String>,
    pub url: Option<String>,
    pub hash: Option<String>,
    pub document_type: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct TenderApiListResponse {
    pub items: Vec<TenderApiResponse>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
    pub source: String,
    pub provenance: String,
}

impl From<TenderSearchItem> for TenderApiResponse {
    fn from(item: TenderSearchItem) -> Self {
        let TenderSearchItem { tender, tender_key } = item;
        let Tender {
            source_id,
            expediente,
            title,
            contracting_authority,
            detail_url,
            summary,
            updated_at,
            publication_dates,
            call_publication_dates,
            estimated_amount_eur,
            amount_without_vat_eur,
            amount_with_vat_eur,
            submission_deadline,
            submission_details,
            planned_duration,
            planned_start_date,
            planned_end_date,
            extension_details,
            payment_details,
            awarding_criteria,
            documents,
            cpv_codes,
            source,
            source_name,
        } = tender;

        Self {
            tender_key,
            source_id,
            expediente,
            title,
            contracting_authority,
            detail_url,
            summary,
            updated_at,
            publication_dates,
            call_publication_dates,
            estimated_amount_eur,
            amount_without_vat_eur,
            amount_with_vat_eur,
            submission_deadline,
            submission_details,
            planned_duration,
            planned_start_date,
            planned_end_date,
            extension_details,
            payment_details,
            awarding_criteria: awarding_criteria
                .into_iter()
                .map(TenderCriterionApiResponse::from)
                .collect(),
            documents: documents
                .into_iter()
                .map(TenderDocumentApiResponse::from)
                .collect(),
            cpv_codes,
            source,
            source_name,
        }
    }
}

impl From<AwardingCriterion> for TenderCriterionApiResponse {
    fn from(criterion: AwardingCriterion) -> Self {
        Self {
            description: criterion.description,
            kind: criterion.kind,
            weight: criterion.weight,
        }
    }
}

impl From<TenderDocument> for TenderDocumentApiResponse {
    fn from(document: TenderDocument) -> Self {
        Self {
            name: document.name,
            url: document.url,
            hash: document.hash,
            document_type: document.document_type,
        }
    }
}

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

/// Search the tenders in this application's own catalog.
#[utoipa::path(
    get,
    path = "/api/v1/tenders",
    tag = "tenders",
    params(
        ("published_on" = Option<String>, Query, description = "Publication date (YYYY-MM-DD)"),
        ("published_from" = Option<String>, Query, description = "First publication date (YYYY-MM-DD)"),
        ("published_to" = Option<String>, Query, description = "Last publication date (YYYY-MM-DD)"),
        ("max_amount" = Option<f64>, Query, description = "Maximum amount excluding VAT, EUR"),
        ("q" = Option<String>, Query, description = "Text search in title and summary"),
        ("include_total" = Option<bool>, Query, description = "Include total matching records"),
        ("limit" = Option<i64>, Query, description = "Page size (maximum 200)"),
        ("offset" = Option<i64>, Query, description = "Number of records to skip"),
    ),
    responses(
        (status = 200, description = "Matching tenders from this application's catalog", body = TenderApiListResponse),
        (status = 400, description = "Invalid date or query"),
        (status = 401, description = "Missing or invalid bearer token"),
        (status = 403, description = "Token lacks tenders:read scope"),
    ),
    security(("bearer" = []))
)]
pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(search): Query<TenderSearch>,
    principal: ApiPrincipal,
) -> CoreResult<Json<TenderApiListResponse>> {
    authorize_oauth_client(&state, &principal, "tenders:read").await?;

    if search
        .published_on
        .as_deref()
        .is_some_and(|date| chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err())
    {
        return Err(CoreError::BadRequest(
            "published_on must be YYYY-MM-DD".into(),
        ));
    }
    for date in [
        search.published_from.as_deref(),
        search.published_to.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() {
            return Err(CoreError::BadRequest(
                "publication dates must be YYYY-MM-DD".into(),
            ));
        }
    }
    if let (Some(from), Some(to)) = (&search.published_from, &search.published_to)
        && from > to
    {
        return Err(CoreError::BadRequest(
            "published_from must not be after published_to".into(),
        ));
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
        .ok_or_else(|| CoreError::ServiceUnavailable("Tender catalog unavailable".into()))?;
    let page = queries.search(&query).await?;
    let items: Vec<TenderApiResponse> = page.items.into_iter().map(Into::into).collect();
    Ok(Json(TenderApiListResponse {
        items,
        total: page.total,
        limit: page.limit,
        offset: page.offset,
        source: "Tenders application catalog".into(),
        provenance:
            "Official PLACSP and aggregated-platform records; see each item's source and detail_url"
                .into(),
    }))
}

/// Return one record identified by its stable, provider-namespaced tender key.
#[utoipa::path(
    get,
    path = "/api/v1/tenders/{tender_key}",
    tag = "tenders",
    params(
        ("tender_key" = String, Path, description = "Stable key: source:official_source_id")
    ),
    responses(
        (status = 200, description = "Tender record", body = TenderApiResponse),
        (status = 404, description = "Tender not found"),
        (status = 401, description = "Missing or invalid bearer token"),
        (status = 403, description = "Token lacks tenders:read scope"),
    ),
    security(("bearer" = []))
)]
pub async fn show(
    State(state): State<Arc<AppState>>,
    Path(tender_key): Path<String>,
    principal: ApiPrincipal,
) -> CoreResult<Json<TenderApiResponse>> {
    authorize_oauth_client(&state, &principal, "tenders:read").await?;
    let queries = state
        .tender_queries
        .as_ref()
        .ok_or_else(|| CoreError::ServiceUnavailable("Tender catalog unavailable".into()))?;
    let item = queries
        .find_by_key(&tender_key)
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("Tender {tender_key}")))?;
    Ok(Json(item.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tenders::entities::{AwardingCriterion, TenderDocument};

    #[test]
    fn external_tender_dto_preserves_identity_and_provenance() {
        let mut tender = Tender {
            source_id: "official-123".into(),
            source: "placsp".into(),
            source_name: "PLACSP".into(),
            title: Some("Example tender".into()),
            detail_url: Some("https://example.test/notice/123".into()),
            ..Default::default()
        };
        tender.awarding_criteria.push(AwardingCriterion {
            description: Some("Price".into()),
            kind: Some("price".into()),
            weight: Some(70.0),
        });
        tender.documents.push(TenderDocument {
            name: Some("specification.pdf".into()),
            url: Some("https://example.test/specification.pdf".into()),
            hash: None,
            document_type: "technical".into(),
        });

        let value = serde_json::to_value(TenderApiResponse::from(TenderSearchItem {
            tender,
            tender_key: "placsp:official-123".into(),
        }))
        .expect("external tender DTO should serialize");

        assert_eq!(value["tender_key"], "placsp:official-123");
        assert_eq!(value["source_id"], "official-123");
        assert_eq!(value["source"], "placsp");
        assert_eq!(value["source_name"], "PLACSP");
        assert_eq!(value["detail_url"], "https://example.test/notice/123");
        assert_eq!(value["awarding_criteria"][0]["weight"], 70.0);
        assert_eq!(value["documents"][0]["document_type"], "technical");
        assert!(value.get("identity_key").is_none());
    }
}

/// Aggregate counts for the local tender catalog.
#[utoipa::path(
    get,
    path = "/api/v1/tenders/overview",
    tag = "tenders",
    responses(
        (status = 200, description = "Catalog totals and source counts"),
        (status = 401, description = "Missing or invalid bearer token"),
        (status = 403, description = "Token lacks tenders:read scope"),
    ),
    security(("bearer" = []))
)]
pub async fn overview(
    State(state): State<Arc<AppState>>,
    principal: ApiPrincipal,
) -> CoreResult<Json<Value>> {
    authorize_oauth_client(&state, &principal, "tenders:read").await?;
    let queries = state
        .tender_queries
        .as_ref()
        .ok_or_else(|| CoreError::ServiceUnavailable("Tender catalog unavailable".into()))?;
    let overview = queries.overview().await?;
    Ok(Json(
        serde_json::to_value(overview).map_err(anyhow::Error::from)?,
    ))
}
