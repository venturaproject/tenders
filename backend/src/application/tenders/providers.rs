//! Inward-facing provider port and source aggregation for tender ingestion.

use std::sync::Arc;

use async_trait::async_trait;

use crate::domain::tenders::entities::Tender;

#[async_trait]
pub trait TenderSourceAdapter: Send + Sync {
    fn source_id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    async fn fetch_tenders(&self) -> Result<Vec<Tender>, String>;
}

pub async fn fetch_all(sources: &[Arc<dyn TenderSourceAdapter>]) -> Result<Vec<Tender>, String> {
    let mut tenders: Vec<Tender> = Vec::new();
    for source in sources {
        tracing::info!(
            source = source.source_id(),
            name = source.display_name(),
            "fetching tenders from source adapter"
        );
        tenders.extend(source.fetch_tenders().await?);
    }
    // Upstream IDs are only unique within their source.
    tenders.sort_by(|left, right| {
        (&left.source, &left.source_id).cmp(&(&right.source, &right.source_id))
    });
    tenders
        .dedup_by(|left, right| left.source == right.source && left.source_id == right.source_id);
    Ok(tenders)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    struct FakeSource {
        key: &'static str,
        tenders: Vec<Tender>,
    }

    #[async_trait]
    impl TenderSourceAdapter for FakeSource {
        fn source_id(&self) -> &'static str {
            self.key
        }

        fn display_name(&self) -> &'static str {
            self.key
        }

        async fn fetch_tenders(&self) -> Result<Vec<Tender>, String> {
            Ok(self.tenders.clone())
        }
    }

    fn tender(source: &str, source_id: &str) -> Tender {
        Tender {
            source: source.to_owned(),
            source_id: source_id.to_owned(),
            ..Tender::default()
        }
    }

    #[tokio::test]
    async fn deduplicates_within_source_but_preserves_cross_source_id_collisions() {
        let sources: Vec<Arc<dyn TenderSourceAdapter>> = vec![
            Arc::new(FakeSource {
                key: "one",
                tenders: vec![tender("one", "notice-1"), tender("one", "notice-1")],
            }),
            Arc::new(FakeSource {
                key: "two",
                tenders: vec![tender("two", "notice-1")],
            }),
        ];

        let tenders = fetch_all(&sources).await.unwrap();
        assert_eq!(tenders.len(), 2);
        assert_eq!(tenders[0].identity_key(), "one:notice-1");
        assert_eq!(tenders[1].identity_key(), "two:notice-1");
    }
}
