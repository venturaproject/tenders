use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail};
use reqwest::{Client, StatusCode, Url};
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Mutex;

const REQUIRED_SCOPE: &str = "tenders:read";
const DEFAULT_PAGE_SIZE: u16 = 50;
const MAX_PAGE_SIZE: u16 = 200;

struct CachedToken {
    access_token: String,
    expires_at: Instant,
}

pub(super) struct TendersApiClient {
    client: Client,
    base_url: Url,
    client_id: String,
    client_secret: String,
    token: Mutex<Option<CachedToken>>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    expires_in: u64,
    #[serde(default)]
    scopes: Vec<String>,
}

#[derive(Debug, Default)]
pub(super) struct SearchFilters {
    pub q: Option<String>,
    pub published_on: Option<String>,
    pub published_from: Option<String>,
    pub published_to: Option<String>,
    pub max_amount: Option<f64>,
    pub limit: Option<u16>,
    pub offset: Option<u64>,
}

impl TendersApiClient {
    pub fn new(api_url: String, client_id: String, client_secret: String) -> anyhow::Result<Self> {
        let mut base_url =
            Url::parse(api_url.trim()).context("TENDERS_API_URL must be an absolute URL")?;
        if !matches!(base_url.scheme(), "http" | "https")
            || base_url.host().is_none()
            || !base_url.username().is_empty()
            || base_url.password().is_some()
            || base_url.query().is_some()
            || base_url.fragment().is_some()
        {
            bail!("TENDERS_API_URL must be an HTTP(S) origin or base path without credentials");
        }
        let is_loopback = base_url.host_str().is_some_and(|host| {
            host.eq_ignore_ascii_case("localhost")
                || host
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|address| address.is_loopback())
        });
        if base_url.scheme() != "https" && !is_loopback {
            bail!("TENDERS_API_URL must use HTTPS except for localhost development");
        }
        if !base_url.path().ends_with('/') {
            let path = format!("{}/", base_url.path());
            base_url.set_path(&path);
        }

        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("Tenders-MCP/", env!("CARGO_PKG_VERSION")))
            .build()
            .context("could not create Tenders API HTTP client")?;
        Ok(Self {
            client,
            base_url,
            client_id,
            client_secret,
            token: Mutex::new(None),
        })
    }

    pub async fn search(&self, filters: SearchFilters) -> anyhow::Result<Value> {
        let limit = filters.limit.unwrap_or(DEFAULT_PAGE_SIZE);
        if !(1..=MAX_PAGE_SIZE).contains(&limit) {
            bail!("limit must be between 1 and {MAX_PAGE_SIZE}");
        }
        if filters
            .max_amount
            .is_some_and(|amount| !amount.is_finite() || amount < 0.0)
        {
            bail!("max_amount must be a non-negative finite number");
        }

        let mut url = self.endpoint(&["api", "v1", "tenders"])?;
        {
            let mut query = url.query_pairs_mut();
            if let Some(q) = filters.q.as_deref() {
                query.append_pair("q", q);
            }
            if let Some(date) = filters.published_on.as_deref() {
                query.append_pair("published_on", date);
            }
            if let Some(date) = filters.published_from.as_deref() {
                query.append_pair("published_from", date);
            }
            if let Some(date) = filters.published_to.as_deref() {
                query.append_pair("published_to", date);
            }
            if let Some(amount) = filters.max_amount {
                query.append_pair("max_amount", &amount.to_string());
            }
            query
                .append_pair("limit", &limit.to_string())
                .append_pair("offset", &filters.offset.unwrap_or_default().to_string());
        }
        self.get_json(url).await
    }

    pub async fn tender(&self, tender_key: &str) -> anyhow::Result<Value> {
        if tender_key.trim().is_empty() || tender_key.len() > 512 {
            bail!("tender_key must contain between 1 and 512 characters");
        }
        let mut url = self.endpoint(&["api", "v1", "tenders"])?;
        url.path_segments_mut()
            .map_err(|_| anyhow!("TENDERS_API_URL cannot be used as a path base"))?
            .push(tender_key);
        self.get_json(url).await
    }

    pub async fn overview(&self) -> anyhow::Result<Value> {
        self.get_json(self.endpoint(&["api", "v1", "tenders", "overview"])?)
            .await
    }

    pub async fn request_sync(&self) -> anyhow::Result<Value> {
        let url = self.endpoint(&["api", "v1", "tender-sync", "run"])?;
        let access_token = self.access_token().await?;
        self.client
            .post(url)
            .bearer_auth(access_token)
            .send()
            .await
            .context("could not reach the Tenders synchronization endpoint")?
            .error_for_status()
            .context("Tenders API rejected the synchronization request")?
            .json()
            .await
            .context("Tenders API returned an invalid synchronization response")
    }

    pub async fn sync_status(&self, job_id: &str) -> anyhow::Result<Value> {
        let mut url = self.endpoint(&["api", "v1", "tender-sync", "jobs"])?;
        url.path_segments_mut()
            .map_err(|_| anyhow!("TENDERS_API_URL cannot be used as a path base"))?
            .push(job_id);
        self.get_json(url).await
    }

    fn endpoint(&self, segments: &[&str]) -> anyhow::Result<Url> {
        let mut url = self.base_url.clone();
        let mut path = url
            .path_segments_mut()
            .map_err(|_| anyhow!("TENDERS_API_URL cannot be used as a path base"))?;
        path.pop_if_empty();
        for segment in segments {
            path.push(segment);
        }
        drop(path);
        Ok(url)
    }

    async fn get_json(&self, url: Url) -> anyhow::Result<Value> {
        for attempt in 0..2 {
            let access_token = self.access_token().await?;
            let response = self
                .client
                .get(url.clone())
                .bearer_auth(access_token)
                .send()
                .await
                .context("could not reach the Tenders API")?;

            if response.status() == StatusCode::UNAUTHORIZED && attempt == 0 {
                *self.token.lock().await = None;
                continue;
            }
            let response = response
                .error_for_status()
                .context("Tenders API rejected the request")?;
            return response
                .json()
                .await
                .context("Tenders API returned invalid JSON");
        }
        bail!("Tenders API rejected the access token")
    }

    async fn access_token(&self) -> anyhow::Result<String> {
        let mut cached = self.token.lock().await;
        if let Some(token) = cached.as_ref()
            && token.expires_at > Instant::now() + Duration::from_secs(30)
        {
            return Ok(token.access_token.clone());
        }

        let response = self
            .client
            .post(self.endpoint(&["api", "ext", "auth", "token"])?)
            .json(&serde_json::json!({
                "client_id": self.client_id,
                "client_secret": self.client_secret,
            }))
            .send()
            .await
            .context("could not reach the Tenders OAuth endpoint")?
            .error_for_status()
            .context("Tenders OAuth rejected the API client credentials")?;
        let grant: TokenResponse = response
            .json()
            .await
            .context("Tenders OAuth returned an invalid token response")?;

        if !grant.scopes.iter().any(|scope| scope == REQUIRED_SCOPE) {
            bail!("the configured API client must have the `{REQUIRED_SCOPE}` scope");
        }
        if grant.access_token.is_empty() || grant.expires_in == 0 {
            bail!("Tenders OAuth returned an empty or already-expired access token");
        }

        let expires_at = Instant::now() + Duration::from_secs(grant.expires_in);
        let access_token = grant.access_token;
        *cached = Some(CachedToken {
            access_token: access_token.clone(),
            expires_at,
        });
        Ok(access_token)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use axum::{
        Json, Router,
        extract::{Path, Query, State},
        http::HeaderMap,
        routing::{get, post},
    };
    use serde_json::{Value, json};

    use super::*;

    #[derive(Clone, Default)]
    struct Counters {
        token_requests: Arc<AtomicUsize>,
        api_requests: Arc<AtomicUsize>,
        sync_requests: Arc<AtomicUsize>,
    }

    async fn issue_token(State(counters): State<Counters>) -> Json<Value> {
        counters.token_requests.fetch_add(1, Ordering::SeqCst);
        Json(json!({
            "access_token": "test-access-token",
            "expires_in": 3600,
            "scopes": ["tenders:read"]
        }))
    }

    async fn search(
        State(counters): State<Counters>,
        headers: HeaderMap,
        Query(query): Query<std::collections::HashMap<String, String>>,
    ) -> Json<Value> {
        counters.api_requests.fetch_add(1, Ordering::SeqCst);
        Json(json!({
            "authorization": headers.get("authorization").and_then(|v| v.to_str().ok()),
            "query": query
        }))
    }

    async fn request_sync(State(counters): State<Counters>, headers: HeaderMap) -> Json<Value> {
        counters.sync_requests.fetch_add(1, Ordering::SeqCst);
        Json(json!({
            "authorization": headers.get("authorization").and_then(|v| v.to_str().ok()),
            "status": "queued",
            "id": "c0a80123-0000-4000-8000-000000000001"
        }))
    }

    async fn sync_status(
        State(counters): State<Counters>,
        headers: HeaderMap,
        Path(id): Path<String>,
    ) -> Json<Value> {
        counters.api_requests.fetch_add(1, Ordering::SeqCst);
        Json(json!({
            "authorization": headers.get("authorization").and_then(|v| v.to_str().ok()),
            "id": id,
            "status": "success",
            "tenders_processed": 17
        }))
    }

    #[tokio::test]
    async fn uses_scoped_oauth_token_and_existing_search_endpoint() {
        let counters = Counters::default();
        let app = Router::new()
            .route("/api/ext/auth/token", post(issue_token))
            .route("/api/v1/tenders", get(search))
            .with_state(counters.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = TendersApiClient::new(
            format!("http://{address}"),
            "test-client".into(),
            "test-secret".into(),
        )
        .unwrap();
        let filters = SearchFilters {
            q: Some("cyber security".into()),
            limit: Some(25),
            offset: Some(50),
            ..SearchFilters::default()
        };
        let first = client.search(filters).await.unwrap();
        let second = client.search(SearchFilters::default()).await.unwrap();
        server.abort();

        assert_eq!(
            first["authorization"], "Bearer test-access-token",
            "MCP must use the issued bearer token"
        );
        assert_eq!(first["query"]["q"], "cyber security");
        assert_eq!(first["query"]["limit"], "25");
        assert_eq!(first["query"]["offset"], "50");
        assert_eq!(second["authorization"], "Bearer test-access-token");
        assert_eq!(counters.token_requests.load(Ordering::SeqCst), 1);
        assert_eq!(counters.api_requests.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn search_rejects_a_page_size_above_the_api_limit() {
        let client = TendersApiClient::new(
            "https://tenders.example.test".into(),
            "test-client".into(),
            "test-secret".into(),
        )
        .unwrap();
        let error = client
            .search(SearchFilters {
                limit: Some(MAX_PAGE_SIZE + 1),
                ..SearchFilters::default()
            })
            .await
            .unwrap_err();
        assert!(error.to_string().contains("limit must be between"));
    }

    #[tokio::test]
    async fn sync_commands_use_the_existing_async_api_endpoints() {
        let counters = Counters::default();
        let app = Router::new()
            .route("/api/ext/auth/token", post(issue_token))
            .route("/api/v1/tender-sync/run", post(request_sync))
            .route("/api/v1/tender-sync/jobs/:id", get(sync_status))
            .with_state(counters.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = TendersApiClient::new(
            format!("http://{address}"),
            "test-client".into(),
            "test-secret".into(),
        )
        .unwrap();
        let requested = client.request_sync().await.unwrap();
        let status = client
            .sync_status(requested["id"].as_str().unwrap())
            .await
            .unwrap();
        server.abort();

        assert_eq!(requested["status"], "queued");
        assert_eq!(requested["authorization"], "Bearer test-access-token");
        assert_eq!(status["status"], "success");
        assert_eq!(status["tenders_processed"], 17);
        assert_eq!(status["authorization"], "Bearer test-access-token");
        assert_eq!(counters.sync_requests.load(Ordering::SeqCst), 1);
        assert_eq!(counters.api_requests.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn api_url_rejects_credentials_and_non_http_schemes() {
        assert!(
            TendersApiClient::new(
                "https://user:password@example.test".into(),
                "client".into(),
                "secret".into()
            )
            .is_err()
        );
        assert!(
            TendersApiClient::new("file:///tmp/api".into(), "client".into(), "secret".into())
                .is_err()
        );
        assert!(
            TendersApiClient::new(
                "http://tenders.example.test".into(),
                "client".into(),
                "secret".into()
            )
            .is_err()
        );
        assert!(
            TendersApiClient::new(
                "http://localhost:8085".into(),
                "client".into(),
                "secret".into()
            )
            .is_ok()
        );
    }
}
