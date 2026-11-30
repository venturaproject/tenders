use std::sync::Arc;

use axum::{Json, extract::State, http::StatusCode, response::Response};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    application::processing::operations::generate::{self, XlsxRequest},
    infrastructure::http::middleware::session::SessionUser,
    state::AppState,
};

#[derive(Deserialize)]
pub struct TenderExportRequest {
    pub source_ids: Vec<String>,
    pub language: Option<String>,
}

/// Export selected tender records while retaining their official provenance.
pub async fn export(
    State(state): State<Arc<AppState>>,
    SessionUser(_user): SessionUser,
    Json(request): Json<TenderExportRequest>,
) -> Result<Response, StatusCode> {
    if request.source_ids.is_empty() || request.source_ids.len() > 5000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let queries = state
        .tender_queries
        .as_ref()
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let tenders = queries
        .selected_for_export(&request.source_ids)
        .await
        .map_err(|error| {
            tracing::error!(%error, "failed to load tenders for export");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    let english = request.language.as_deref() == Some("en");
    let columns = if english {
        vec![
            "Tender title",
            "Reference",
            "Contracting authority",
            "Value excl. VAT (EUR)",
            "Value incl. VAT (EUR)",
            "Submission deadline",
            "Source",
            "Official notice URL",
        ]
    } else {
        vec![
            "Título de la licitación",
            "Expediente",
            "Órgano de contratación",
            "Importe sin IVA (EUR)",
            "Importe con IVA (EUR)",
            "Fecha límite de presentación",
            "Fuente",
            "URL del anuncio oficial",
        ]
    };
    let rows: Vec<Value> = tenders
        .iter()
        .map(|item| {
            let tender = &item.tender;
            json!([
                tender.title,
                tender.expediente,
                tender.contracting_authority,
                tender.amount_without_vat_eur,
                tender.amount_with_vat_eur,
                tender.submission_deadline,
                if tender.source_name.is_empty() {
                    tender.source.clone()
                } else {
                    tender.source_name.clone()
                },
                tender.detail_url,
            ])
        })
        .collect();
    if rows.is_empty() {
        return Err(StatusCode::NOT_FOUND);
    }
    let options = crate::application::processing::operations::generate::XlsxOptions {
        sheet_name: if english { "Tenders" } else { "Licitaciones" }.into(),
        auto_filter: true,
        ..Default::default()
    };
    let request = XlsxRequest {
        columns: columns.into_iter().map(str::to_string).collect(),
        rows,
        options,
    };
    let bytes = generate::from_request(&request).map_err(|error| {
        tracing::error!(%error, "failed to generate tender export workbook");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    Ok(super::process_common::attachment(
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        if english {
            "tenders.xlsx"
        } else {
            "licitaciones.xlsx"
        },
        bytes,
    ))
}
