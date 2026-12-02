//! PLACSP Atom/CODICE HTTP adapter. Protocol, pagination, and network limits
//! live in infrastructure; parsed records are returned through the app port.

use std::{collections::HashSet, sync::Arc, time::Duration};

use async_trait::async_trait;
use time::OffsetDateTime;

use super::source::{SourceTender, next_page, parse_feed};
use crate::{
    application::application_settings::ApplicationSettingsService,
    application::tenders::providers::TenderSourceAdapter, domain::tenders::entities::Tender,
};

const SOURCES: [(&str, &str); 2] = [
    (
        "placsp",
        "https://contrataciondelsectorpublico.gob.es/sindicacion/sindicacion_643/licitacionesPerfilesContratanteCompleto3.atom",
    ),
    (
        "aggregated",
        "https://contrataciondelsectorpublico.gob.es/sindicacion/sindicacion_1044/PlataformasAgregadasSinMenores.atom",
    ),
];
const MAX_FEED_BYTES: usize = 64 * 1024 * 1024;
const MAX_PAGES: usize = 250;
const MAX_REQUEST_ATTEMPTS: u8 = 3;

#[async_trait]
trait FeedPageClient: Send + Sync {
    async fn get_page(&self, url: &str) -> Result<Vec<u8>, String>;
}

struct HttpFeedPageClient {
    client: reqwest::Client,
}

impl HttpFeedPageClient {
    fn new() -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .user_agent("Tenders/0.1 (public procurement open-data consumer)")
            .timeout(Duration::from_secs(120))
            .read_timeout(Duration::from_secs(30))
            .build()
            .map_err(|error| format!("cannot create HTTP client: {error}"))?;
        Ok(Self { client })
    }
}

#[async_trait]
impl FeedPageClient for HttpFeedPageClient {
    async fn get_page(&self, url: &str) -> Result<Vec<u8>, String> {
        for attempt in 1..=MAX_REQUEST_ATTEMPTS {
            let result: Result<Result<Vec<u8>, String>, reqwest::Error> = async {
                let response = self.client.get(url).send().await?;
                if response
                    .content_length()
                    .is_some_and(|length| length > MAX_FEED_BYTES as u64)
                {
                    return Ok(Err("response exceeds the 64 MiB safety limit".to_owned()));
                }
                let mut response = response.error_for_status()?;
                let mut body = Vec::new();
                while let Some(chunk) = response.chunk().await? {
                    if body.len().saturating_add(chunk.len()) > MAX_FEED_BYTES {
                        return Ok(Err("response exceeds the 64 MiB safety limit".to_owned()));
                    }
                    body.extend_from_slice(&chunk);
                }
                Ok(Ok(body))
            }
            .await;

            match result {
                Ok(Ok(bytes)) => return Ok(bytes),
                Ok(Err(error)) => return Err(error),
                Err(error)
                    if attempt < MAX_REQUEST_ATTEMPTS && is_retryable_request_error(&error) =>
                {
                    tracing::warn!(
                        url,
                        attempt,
                        error = %format!("{error:#}"),
                        "transient tender feed request failure; retrying"
                    );
                    tokio::time::sleep(Duration::from_secs(u64::from(attempt))).await;
                }
                Err(error) => return Err(format!("{error:#}")),
            }
        }
        unreachable!("request attempts always return or error")
    }
}

fn is_retryable_request_error(error: &reqwest::Error) -> bool {
    error.is_timeout()
        || error.is_connect()
        || error.is_body()
        || error.status().is_some_and(|status| {
            status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
        })
}

pub struct PlacspAtomAdapter {
    settings: Arc<ApplicationSettingsService>,
}

impl PlacspAtomAdapter {
    pub fn new(settings: Arc<ApplicationSettingsService>) -> Self {
        Self { settings }
    }
}

#[async_trait]
impl TenderSourceAdapter for PlacspAtomAdapter {
    fn source_id(&self) -> &'static str {
        "placsp"
    }

    fn display_name(&self) -> &'static str {
        "Plataforma de Contratación del Sector Público (PLACSP)"
    }

    async fn fetch_tenders(&self) -> Result<Vec<Tender>, String> {
        let client = HttpFeedPageClient::new()?;
        let settings = self
            .settings
            .load()
            .await
            .map_err(|error| format!("could not load application source settings: {error}"))?;
        let cutoff = OffsetDateTime::now_utc() - time::Duration::days(7);
        let mut all = Vec::new();
        for (source, url) in SOURCES {
            if !settings
                .enabled_tender_sources
                .iter()
                .any(|item| item == source)
            {
                continue;
            }
            all.extend(
                fetch_source(
                    &client,
                    source,
                    url,
                    cutoff,
                    MAX_PAGES,
                    MAX_FEED_BYTES,
                    Duration::from_millis(100),
                )
                .await?,
            );
        }
        all.sort_by(|left, right| {
            (&left.source, &left.source_id).cmp(&(&right.source, &right.source_id))
        });
        all.dedup_by(|left, right| {
            left.source == right.source && left.source_id == right.source_id
        });
        Ok(all.into_iter().map(to_tender).collect())
    }
}

async fn fetch_source(
    client: &dyn FeedPageClient,
    source: &str,
    first_url: &str,
    cutoff: time::OffsetDateTime,
    max_pages: usize,
    max_feed_bytes: usize,
    page_delay: Duration,
) -> Result<Vec<SourceTender>, String> {
    let mut tenders = Vec::new();
    let mut page_url = Some(first_url.to_owned());
    let mut seen_pages = HashSet::new();
    for page in 0..max_pages {
        let Some(current_url) = page_url.take() else {
            break;
        };
        if !seen_pages.insert(current_url.clone()) {
            return Err(format!("{source} feed contains a pagination loop"));
        }
        let bytes = client
            .get_page(&current_url)
            .await
            .map_err(|error| format!("{source} feed page request failed: {error}"))?;
        if bytes.len() > max_feed_bytes {
            return Err(format!(
                "{source} feed page exceeds the {max_feed_bytes}-byte safety limit"
            ));
        }
        let xml = std::str::from_utf8(&bytes)
            .map_err(|error| format!("{source} feed is not valid UTF-8: {error}"))?;
        let page_tenders = parse_feed(xml, source)?;
        let updated_values: Vec<_> = page_tenders
            .iter()
            .filter_map(|tender| tender.updated_at.as_deref())
            .filter_map(|updated| {
                OffsetDateTime::parse(updated, &time::format_description::well_known::Rfc3339).ok()
            })
            .collect();
        let older_than_cutoff =
            !updated_values.is_empty() && updated_values.iter().all(|updated| *updated < cutoff);
        page_url = next_page(xml)?;
        tenders.extend(page_tenders);
        if older_than_cutoff || page_url.is_none() {
            break;
        }
        if page == max_pages - 1 {
            return Err(format!(
                "{source} feed pagination exceeded the {max_pages}-page safety cap; refusing a partial sync"
            ));
        }
        if !page_delay.is_zero() {
            tokio::time::sleep(page_delay).await;
        }
    }
    Ok(tenders)
}

fn to_tender(mut source_tender: SourceTender) -> Tender {
    source_tender.source_name = match source_tender.source.as_str() {
        "placsp" => "Plataforma de Contratación del Sector Público (PLACSP)",
        "aggregated" => "Plataformas Agregadas",
        _ => "Unknown source",
    }
    .to_owned();
    Tender {
        source_id: source_tender.source_id,
        expediente: source_tender.expediente,
        title: source_tender.title,
        contracting_authority: source_tender.contracting_authority,
        detail_url: source_tender.detail_url,
        summary: source_tender.summary,
        updated_at: source_tender.updated_at,
        publication_dates: source_tender.publication_dates,
        call_publication_dates: source_tender.call_publication_dates,
        estimated_amount_eur: source_tender.estimated_amount_eur,
        amount_without_vat_eur: source_tender.amount_without_vat_eur,
        amount_with_vat_eur: source_tender.amount_with_vat_eur,
        submission_deadline: source_tender.submission_deadline,
        submission_details: source_tender.submission_details,
        planned_duration: source_tender.planned_duration,
        planned_start_date: source_tender.planned_start_date,
        planned_end_date: source_tender.planned_end_date,
        extension_details: source_tender.extension_details,
        payment_details: source_tender.payment_details,
        awarding_criteria: source_tender.awarding_criteria,
        documents: source_tender.documents,
        cpv_codes: source_tender.cpv_codes,
        source: source_tender.source,
        source_name: source_tender.source_name,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::{collections::HashMap, sync::Mutex};

    use super::*;

    #[derive(Default)]
    struct FakeFeed {
        pages: Mutex<HashMap<String, Result<Vec<u8>, String>>>,
    }

    impl FakeFeed {
        fn with_pages(pages: &[(&str, Result<&str, &str>)]) -> Self {
            Self {
                pages: Mutex::new(
                    pages
                        .iter()
                        .map(|(url, body)| {
                            (
                                (*url).to_owned(),
                                body.as_ref()
                                    .map(|body| body.as_bytes().to_vec())
                                    .map_err(|error| (*error).to_owned()),
                            )
                        })
                        .collect(),
                ),
            }
        }
    }

    #[async_trait]
    impl FeedPageClient for FakeFeed {
        async fn get_page(&self, url: &str) -> Result<Vec<u8>, String> {
            self.pages
                .lock()
                .unwrap()
                .get(url)
                .cloned()
                .unwrap_or_else(|| Err(format!("unexpected URL {url}")))
        }
    }

    fn page(id: &str, title: &str, next: Option<&str>) -> String {
        let next_link = next
            .map(|url| format!(r#"<link rel="next" href="{url}"/>"#))
            .unwrap_or_default();
        format!(
            r#"<feed xmlns="http://www.w3.org/2005/Atom">
              <entry><id>{id}</id><title>{title}</title><link rel="alternate" href="https://official.test/{id}"/></entry>
              {next_link}
            </feed>"#
        )
    }

    fn recent_cutoff() -> time::OffsetDateTime {
        OffsetDateTime::now_utc() - time::Duration::days(7)
    }

    #[tokio::test]
    async fn follows_next_page_and_maps_official_provenance() {
        let first = page("notice-1", "Título oficial", Some("page-2"));
        let second = page("notice-2", "Segundo título", None);
        let client = FakeFeed::with_pages(&[("page-1", Ok(&first)), ("page-2", Ok(&second))]);
        let tenders = fetch_source(
            &client,
            "placsp",
            "page-1",
            recent_cutoff(),
            MAX_PAGES,
            MAX_FEED_BYTES,
            Duration::ZERO,
        )
        .await
        .unwrap();

        assert_eq!(tenders.len(), 2);
        let mapped = to_tender(tenders.into_iter().next().unwrap());
        assert_eq!(mapped.source_id, "notice-1");
        assert_eq!(mapped.title.as_deref(), Some("Título oficial"));
        assert_eq!(
            mapped.detail_url.as_deref(),
            Some("https://official.test/notice-1")
        );
        assert_eq!(mapped.source, "placsp");
        assert_eq!(
            mapped.source_name,
            "Plataforma de Contratación del Sector Público (PLACSP)"
        );
    }

    #[tokio::test]
    async fn page_failure_rejects_the_feed_instead_of_returning_partial_records() {
        let first = page("notice-1", "Título oficial", Some("page-2"));
        let client = FakeFeed::with_pages(&[
            ("page-1", Ok(&first)),
            ("page-2", Err("upstream unavailable")),
        ]);
        let error = fetch_source(
            &client,
            "placsp",
            "page-1",
            recent_cutoff(),
            MAX_PAGES,
            MAX_FEED_BYTES,
            Duration::ZERO,
        )
        .await
        .unwrap_err();
        assert!(error.contains("upstream unavailable"));
    }

    #[tokio::test]
    async fn pagination_loop_is_rejected() {
        let first = page("notice-1", "Título oficial", Some("page-1"));
        let client = FakeFeed::with_pages(&[("page-1", Ok(&first))]);
        let error = fetch_source(
            &client,
            "placsp",
            "page-1",
            recent_cutoff(),
            MAX_PAGES,
            MAX_FEED_BYTES,
            Duration::ZERO,
        )
        .await
        .unwrap_err();
        assert!(error.contains("pagination loop"));
    }

    #[tokio::test]
    async fn feed_page_size_limit_is_enforced() {
        let client = FakeFeed::with_pages(&[("page-1", Ok("12345"))]);
        let error = fetch_source(
            &client,
            "placsp",
            "page-1",
            recent_cutoff(),
            MAX_PAGES,
            4,
            Duration::ZERO,
        )
        .await
        .unwrap_err();
        assert!(error.contains("4-byte safety limit"));
    }

    #[tokio::test]
    async fn page_cap_rejects_a_partial_feed() {
        let first = page("notice-1", "Título oficial", Some("page-2"));
        let second = page("notice-2", "Segundo", Some("page-3"));
        let client = FakeFeed::with_pages(&[("page-1", Ok(&first)), ("page-2", Ok(&second))]);
        let error = fetch_source(
            &client,
            "placsp",
            "page-1",
            recent_cutoff(),
            2,
            MAX_FEED_BYTES,
            Duration::ZERO,
        )
        .await
        .unwrap_err();
        assert!(error.contains("2-page safety cap"));
    }
}
