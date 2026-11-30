use serde::{Deserialize, Serialize};

/// Canonical tender record shared by provider adapters and application use cases.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Tender {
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
    #[serde(default)]
    pub submission_details: Option<String>,
    #[serde(default)]
    pub planned_duration: Option<String>,
    #[serde(default)]
    pub planned_start_date: Option<String>,
    #[serde(default)]
    pub planned_end_date: Option<String>,
    #[serde(default)]
    pub extension_details: Option<String>,
    #[serde(default)]
    pub payment_details: Option<String>,
    #[serde(default)]
    pub awarding_criteria: Vec<AwardingCriterion>,
    #[serde(default)]
    pub documents: Vec<TenderDocument>,
    pub cpv_codes: Vec<String>,
    /// Stable source key (not a localized label).
    pub source: String,
    /// Name shown to users, retained for data provenance.
    #[serde(default)]
    pub source_name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct AwardingCriterion {
    pub description: Option<String>,
    pub kind: Option<String>,
    pub weight: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct TenderDocument {
    pub name: Option<String>,
    pub url: Option<String>,
    pub hash: Option<String>,
    pub document_type: String,
}

impl Tender {
    /// Stable storage/API selection key, distinct from the provider's original ID.
    pub fn identity_key(&self) -> String {
        format!("{}:{}", self.source, self.source_id)
    }
}
