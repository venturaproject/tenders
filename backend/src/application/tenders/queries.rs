//! CQRS read use cases and read-side persistence port for the tender workspace.

use std::sync::Arc;

use crate::domain::tenders::entities::Tender;

use crate::core::errors::CoreResult;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TenderSearchItem {
    #[serde(flatten)]
    pub tender: Tender,
    pub tender_key: String,
}

#[derive(Debug, Clone)]
pub struct TenderSearchQuery {
    pub published_on: Option<String>,
    pub published_from: Option<String>,
    pub published_to: Option<String>,
    pub max_amount: Option<f64>,
    pub q: Option<String>,
    pub include_total: bool,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone)]
pub struct TenderSearchPage {
    pub items: Vec<TenderSearchItem>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TenderOverview {
    pub total: i64,
    pub last_7_days: i64,
    pub last_30_days: i64,
    pub daily: Vec<TenderActivityDay>,
    pub sources: Vec<TenderSourceCount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TenderActivityDay {
    pub date: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TenderSourceCount {
    pub source: String,
    pub source_name: String,
    pub count: i64,
}

#[async_trait]
pub trait TenderReadRepository: Send + Sync {
    async fn search(&self, query: &TenderSearchQuery) -> CoreResult<TenderSearchPage>;
    async fn overview(&self) -> CoreResult<TenderOverview>;
    async fn find_by_key(&self, tender_key: &str) -> CoreResult<Option<TenderSearchItem>>;
    async fn selected_for_export(&self, source_ids: &[String])
    -> CoreResult<Vec<TenderSearchItem>>;
}

pub struct TenderQueries {
    repository: Arc<dyn TenderReadRepository>,
}

impl TenderQueries {
    pub fn new(repository: Arc<dyn TenderReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn search(&self, query: &TenderSearchQuery) -> CoreResult<TenderSearchPage> {
        self.repository.search(query).await
    }

    pub async fn overview(&self) -> CoreResult<TenderOverview> {
        self.repository.overview().await
    }

    pub async fn find_by_key(&self, tender_key: &str) -> CoreResult<Option<TenderSearchItem>> {
        self.repository.find_by_key(tender_key).await
    }

    pub async fn selected_for_export(&self, ids: &[String]) -> CoreResult<Vec<TenderSearchItem>> {
        self.repository.selected_for_export(ids).await
    }
}
