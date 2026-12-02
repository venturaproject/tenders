//! Application use cases and persistence ports for searches and alerts.

use std::{collections::BTreeMap, sync::Arc};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::domain::tenders::entities::Tender;

use crate::core::errors::{CoreError, CoreResult};
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct SavedSearchFilters {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_amount: Option<String>,
    #[serde(flatten)]
    pub additional: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SavedTenderSearch {
    pub id: Uuid,
    pub name: String,
    pub filters: SavedSearchFilters,
    pub alerts_enabled: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TenderNotification {
    pub id: Uuid,
    pub title: String,
    pub message: String,
    pub detail_url: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub read_at: Option<OffsetDateTime>,
    pub type_color: String,
    #[serde(default)]
    pub notification_data: serde_json::Value,
}

#[async_trait]
pub trait TenderWorkspaceRepository: Send + Sync {
    async fn saved_searches(&self, user_id: Uuid) -> CoreResult<Vec<SavedTenderSearch>>;
    async fn create_saved_search(
        &self,
        user_id: Uuid,
        name: &str,
        filters: SavedSearchFilters,
        alerts_enabled: bool,
    ) -> CoreResult<SavedTenderSearch>;
    async fn update_saved_search(
        &self,
        user_id: Uuid,
        id: Uuid,
        name: &str,
        filters: SavedSearchFilters,
        alerts_enabled: bool,
    ) -> CoreResult<Option<SavedTenderSearch>>;
    async fn delete_saved_search(&self, user_id: Uuid, id: Uuid) -> CoreResult<bool>;
    async fn notifications(&self, user_id: Uuid) -> CoreResult<(Vec<TenderNotification>, i64)>;
    async fn mark_notification_read(&self, user_id: Uuid, id: Uuid) -> CoreResult<bool>;
    async fn mark_all_notifications_read(&self, user_id: Uuid) -> CoreResult<()>;
    async fn delete_notification(&self, user_id: Uuid, id: Uuid) -> CoreResult<bool>;
    async fn delete_all_notifications(&self, user_id: Uuid) -> CoreResult<()>;
}

pub struct TenderWorkspaceService {
    repository: Arc<dyn TenderWorkspaceRepository>,
}

impl TenderWorkspaceService {
    pub fn new(repository: Arc<dyn TenderWorkspaceRepository>) -> Self {
        Self { repository }
    }

    pub async fn saved_searches(&self, user_id: Uuid) -> CoreResult<Vec<SavedTenderSearch>> {
        self.repository.saved_searches(user_id).await
    }

    pub async fn create_saved_search(
        &self,
        user_id: Uuid,
        name: String,
        filters: SavedSearchFilters,
        alerts_enabled: bool,
    ) -> CoreResult<SavedTenderSearch> {
        let name = validate_saved_search(&name, &filters)?;
        self.repository
            .create_saved_search(user_id, name, filters, alerts_enabled)
            .await
    }

    pub async fn update_saved_search(
        &self,
        user_id: Uuid,
        id: Uuid,
        name: String,
        filters: SavedSearchFilters,
        alerts_enabled: bool,
    ) -> CoreResult<SavedTenderSearch> {
        let name = validate_saved_search(&name, &filters)?;
        self.repository
            .update_saved_search(user_id, id, name, filters, alerts_enabled)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("Saved search {id}")))
    }

    pub async fn delete_saved_search(&self, user_id: Uuid, id: Uuid) -> CoreResult<()> {
        if self.repository.delete_saved_search(user_id, id).await? {
            Ok(())
        } else {
            Err(CoreError::NotFound(format!("Saved search {id}")))
        }
    }

    pub async fn notifications(&self, user_id: Uuid) -> CoreResult<(Vec<TenderNotification>, i64)> {
        self.repository.notifications(user_id).await
    }

    pub async fn mark_notification_read(&self, user_id: Uuid, id: Uuid) -> CoreResult<()> {
        if self.repository.mark_notification_read(user_id, id).await? {
            Ok(())
        } else {
            Err(CoreError::NotFound(format!("Notification {id}")))
        }
    }

    pub async fn mark_all_notifications_read(&self, user_id: Uuid) -> CoreResult<()> {
        self.repository.mark_all_notifications_read(user_id).await
    }

    pub async fn delete_notification(&self, user_id: Uuid, id: Uuid) -> CoreResult<()> {
        if self.repository.delete_notification(user_id, id).await? {
            Ok(())
        } else {
            Err(CoreError::NotFound(format!("Notification {id}")))
        }
    }

    pub async fn delete_all_notifications(&self, user_id: Uuid) -> CoreResult<()> {
        self.repository.delete_all_notifications(user_id).await
    }
}

fn validate_saved_search<'a>(name: &'a str, filters: &SavedSearchFilters) -> CoreResult<&'a str> {
    let name = name.trim();
    let valid_date = |date: Option<&str>| {
        date.is_none_or(|value| crate::time_utils::parse_date(value).is_some())
    };
    let valid_amount = filters.max_amount.as_deref().is_none_or(|value| {
        value
            .parse::<f64>()
            .is_ok_and(|amount| amount.is_finite() && amount >= 0.0)
    });
    let valid_range = match (&filters.published_from, &filters.published_to) {
        (Some(from), Some(to)) => from <= to,
        _ => true,
    };
    if name.is_empty()
        || name.chars().count() > 100
        || filters.q.as_ref().is_some_and(|q| q.chars().count() > 300)
        || !valid_date(filters.published_on.as_deref())
        || !valid_date(filters.published_from.as_deref())
        || !valid_date(filters.published_to.as_deref())
        || !valid_range
        || !valid_amount
    {
        return Err(CoreError::InvalidInput(
            "Invalid saved-search name or filters".into(),
        ));
    }
    Ok(name)
}

/// Alert matching intentionally ignores saved publication dates; these bound
/// a search view and do not decide if a tender is newly discovered.
pub fn matches_new_tender(search: &SavedTenderSearch, tender: &Tender) -> bool {
    if !search.alerts_enabled {
        return false;
    }
    if let Some(maximum) = search.filters.max_amount.as_deref() {
        let Ok(maximum) = maximum.parse::<f64>() else {
            return false;
        };
        if tender
            .amount_without_vat_eur
            .is_none_or(|amount| amount > maximum)
        {
            return false;
        }
    }
    let Some(query) = search
        .filters
        .q
        .as_deref()
        .filter(|query| !query.trim().is_empty())
    else {
        return true;
    };
    let terms = query
        .split(|character: char| !character.is_alphanumeric())
        .filter(|term| term.chars().count() > 2)
        .map(str::to_lowercase)
        .collect::<Vec<_>>();
    !terms.is_empty()
        && terms.iter().any(|term| {
            tender
                .title
                .as_deref()
                .unwrap_or_default()
                .to_lowercase()
                .contains(term)
                || tender
                    .summary
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(term)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(filters: SavedSearchFilters) -> SavedTenderSearch {
        SavedTenderSearch {
            id: Uuid::new_v4(),
            name: "search".into(),
            filters,
            alerts_enabled: true,
            created_at: OffsetDateTime::now_utc(),
            updated_at: OffsetDateTime::now_utc(),
        }
    }

    #[test]
    fn alert_matching_applies_keywords_and_budget_but_not_saved_dates() {
        let saved = search(SavedSearchFilters {
            q: Some("plataforma contratación".into()),
            published_from: Some("2020-01-01".into()),
            published_to: Some("2020-12-31".into()),
            max_amount: Some("50000".into()),
            ..Default::default()
        });
        let tender = Tender {
            title: Some("Nueva plataforma de contratación".into()),
            amount_without_vat_eur: Some(49_000.0),
            publication_dates: vec!["2026-11-29".into()],
            ..Default::default()
        };
        assert!(matches_new_tender(&saved, &tender));
    }

    #[test]
    fn disabled_alerts_and_over_budget_tenders_do_not_match() {
        let mut saved = search(SavedSearchFilters {
            max_amount: Some("50000".into()),
            ..Default::default()
        });
        let tender = Tender {
            title: Some("Servicios cloud".into()),
            amount_without_vat_eur: Some(50_001.0),
            ..Default::default()
        };
        assert!(!matches_new_tender(&saved, &tender));
        saved.alerts_enabled = false;
        assert!(!matches_new_tender(&saved, &tender));
    }

    #[test]
    fn saved_search_validation_rejects_invalid_dates_and_budgets() {
        let invalid_date = SavedSearchFilters {
            published_from: Some("yesterday".into()),
            ..Default::default()
        };
        assert!(validate_saved_search("Search", &invalid_date).is_err());
        let invalid_budget = SavedSearchFilters {
            max_amount: Some("-3".into()),
            ..Default::default()
        };
        assert!(validate_saved_search("Search", &invalid_budget).is_err());
        let reversed_range = SavedSearchFilters {
            published_from: Some("2026-12-01".into()),
            published_to: Some("2026-01-01".into()),
            ..Default::default()
        };
        assert!(validate_saved_search("Search", &reversed_range).is_err());
    }
}
