//! OpenAPI document for the public processing API.
//!
//! Only the endpoints an external integrator calls are described here — the
//! session-cookie admin routes under `/api/v1/*` are intentionally excluded.
//!
//! Served (spec + Scalar UI at `/api/docs` + Swagger UI at `/api/swagger`) only
//! when [`crate::config::Config::enable_api_docs`]
//! is true; see [`super::router`].

use utoipa::{
    Modify, OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme},
};

use crate::domain::processing::entities::{
    FileFormat, ParseError, ParseOptions, ParseStats, ParsedFile, Timings,
};

/// `multipart/form-data` body: a single spreadsheet upload.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct UploadForm {
    /// Spreadsheet to process — `.xlsx`, `.xls`, `.ods` or `.csv`.
    #[schema(value_type = String, format = Binary)]
    pub file: String,
}

/// `multipart/form-data` body: a JSON `schema` field plus the `file`.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct SchemaFileForm {
    /// Validation schema as a JSON string.
    pub schema: String,
    #[schema(value_type = String, format = Binary)]
    pub file: String,
}

/// `multipart/form-data` body: a JSON `spec` field plus the `file`.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct SpecFileForm {
    /// Transform spec as a JSON string.
    pub spec: String,
    #[schema(value_type = String, format = Binary)]
    pub file: String,
}

/// `multipart/form-data` body: a JSON `pipeline` field plus the `file`.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct PipelineFileForm {
    /// Pipeline definition as a JSON string (`{ "steps": [ ... ] }`).
    pub pipeline: String,
    #[schema(value_type = String, format = Binary)]
    pub file: String,
}

/// `multipart/form-data` body: two spreadsheets to compare.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct DiffForm {
    #[schema(value_type = String, format = Binary)]
    pub a: String,
    #[schema(value_type = String, format = Binary)]
    pub b: String,
}

/// `multipart/form-data` body: two or more PDFs to concatenate (repeat `file`).
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct MergeForm {
    #[schema(value_type = Vec<String>, format = Binary)]
    pub file: Vec<String>,
}

/// JSON body for `POST /api/process/batch`.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct BatchBody {
    /// Sub-directory under `BATCH_BASE_DIR` to scan. `..` and absolute paths
    /// are rejected. Omit to scan the base directory itself.
    #[schema(example = "incoming/2026-02")]
    pub path: Option<String>,
    /// Parse options applied to every file in the batch.
    pub options: Option<ParseOptions>,
    /// URL to POST the job's final state to on completion (overrides
    /// `WEBHOOK_URL`).
    pub webhook_url: Option<String>,
    /// When set, each input is converted and written to a downloadable result
    /// file: `{ "to": "csv|json|ndjson|xlsx", "transform": { ... } }`.
    #[schema(value_type = Object)]
    pub output: Option<serde_json::Value>,
}

/// `multipart/form-data` body: a PDF plus an optional extraction `schema`.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct ExtractForm {
    #[schema(value_type = String, format = Binary)]
    pub file: String,
    /// JSON string: `{ "instruction": "...", "fields": ["name", "qty", ...],
    /// "redact_pii": false }`. Omit for the default (line items as
    /// name/quantity/unit_price/total, no redaction).
    pub schema: Option<String>,
}

/// `multipart/form-data` body: an image plus an optional OCR instruction.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct OcrForm {
    /// png / jpeg / gif / webp — sniffed by magic bytes.
    #[schema(value_type = String, format = Binary)]
    pub file: String,
    /// Overrides the default "transcribe everything, verbatim" instruction.
    pub prompt: Option<String>,
}

/// JSON body for the external OAuth2 token endpoint.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct TokenBody {
    pub client_id: String,
    pub client_secret: String,
}

/// JSON body for the refresh endpoint.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct RefreshBody {
    pub refresh_token: String,
}

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "api_key",
            SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::with_description(
                "x-api-key",
                "Static service API key.",
            ))),
        );
        components.add_security_scheme(
            "bearer",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .description(Some(
                        "OAuth2 client-credentials access token from `POST /api/ext/auth/token`.",
                    ))
                    .build(),
            ),
        );
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Tenders public procurement API",
        version = "0.1.0",
        description = "Fast spreadsheet parsing, validation, transformation and \
                        comparison. Authenticate with a static `x-api-key` header \
                        or an OAuth2 bearer token. `files:read` covers profile / \
                        validate / diff / job reads; `files:write` covers process \
                        / convert / transform / pipeline / batch. `/api/ocr` uses \
                        `ocr:read` (aliased to `files:read`, so an existing \
                        `files:*` client already has it) and is only reachable \
                        when the server has `OCR_LLM_API_KEY` configured. \
                        `tenders:read` grants read-only access to this application's \
                        own tender catalog at `/api/v1/tenders`; the separate \
                        `tenders:sync` scope can enqueue and inspect manual catalog \
                        synchronization jobs.",
    ),
    servers((url = "/", description = "This host")),
    paths(
        crate::infrastructure::http::handlers::process::handle,
        crate::infrastructure::http::handlers::process_ops::profile,
        crate::infrastructure::http::handlers::process_ops::validate,
        crate::infrastructure::http::handlers::process_ops::convert,
        crate::infrastructure::http::handlers::process_ops::transform,
        crate::infrastructure::http::handlers::process_ops::diff,
        crate::infrastructure::http::handlers::process_ops::pipeline,
        crate::infrastructure::http::handlers::generate::xlsx,
        crate::infrastructure::http::handlers::pdf::info,
        crate::infrastructure::http::handlers::pdf::text,
        crate::infrastructure::http::handlers::pdf::forms,
        crate::infrastructure::http::handlers::pdf::split,
        crate::infrastructure::http::handlers::pdf::merge,
        crate::infrastructure::http::handlers::pdf::extract,
        crate::infrastructure::http::handlers::ocr::handle,
        crate::infrastructure::http::handlers::batch::handle,
        crate::infrastructure::http::handlers::jobs::handle,
        crate::infrastructure::http::handlers::jobs::results,
        crate::infrastructure::http::handlers::jobs::result_file,
        crate::infrastructure::http::handlers::ext_auth::token,
        crate::infrastructure::http::handlers::ext_auth::refresh,
        crate::infrastructure::http::handlers::tender_api::list,
        crate::infrastructure::http::handlers::tender_api::show,
        crate::infrastructure::http::handlers::tender_api::overview,
        crate::infrastructure::http::handlers::tender_sync::run,
        crate::infrastructure::http::handlers::tender_sync::job_status,
    ),
    components(schemas(
        ParsedFile, ParseOptions, ParseStats, ParseError, Timings, FileFormat,
        UploadForm, SchemaFileForm, SpecFileForm, PipelineFileForm, DiffForm, MergeForm,
        ExtractForm, OcrForm, BatchBody, TokenBody, RefreshBody,
        crate::application::processing::operations::generate::XlsxRequest,
        crate::application::processing::operations::generate::XlsxOptions,
        crate::infrastructure::http::handlers::tender_api::TenderApiListResponse,
        crate::infrastructure::http::handlers::tender_api::TenderApiResponse,
        crate::infrastructure::http::handlers::tender_api::TenderCriterionApiResponse,
        crate::infrastructure::http::handlers::tender_api::TenderDocumentApiResponse,
        crate::infrastructure::http::handlers::tender_sync::ManualSyncAcceptedResponse,
        crate::infrastructure::http::handlers::tender_sync::ManualSyncJobResponse,
        crate::application::processing::pdf::info::PdfInfo,
        crate::application::processing::pdf::info::Metadata,
        crate::application::processing::pdf::info::PageSize,
        crate::application::processing::pdf::text::TextResult,
        crate::application::processing::pdf::text::PageText,
        crate::application::processing::pdf::forms::FormResult,
        crate::application::processing::pdf::forms::Field,
        crate::application::ocr::OcrResult,
        crate::application::ocr::ExtractResult,
        crate::application::ocr::Usage,
    )),
    tags(
        (name = "processing", description = "Synchronous operations on an uploaded file"),
        (name = "pdf", description = "PDF inspection and page manipulation"),
        (name = "ocr", description = "Text extraction from an image via a vision LLM"),
        (name = "batch", description = "Asynchronous multi-file jobs"),
        (name = "jobs", description = "Job status and downloadable results"),
        (name = "auth", description = "OAuth2 client-credentials for external clients"),
        (name = "tenders", description = "Read access to tenders stored in this application and separately scoped manual synchronization commands"),
    ),
    modifiers(&SecurityAddon),
)]
pub struct ApiDoc;
