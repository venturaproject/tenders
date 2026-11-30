//! Descriptive role/permission catalogue for the admin UI.
//!
//! These are *management* records surfaced by `/api/v1/roles` and
//! `/api/v1/permissions`. Actual API authorisation still runs off
//! [`crate::domain::auth::entities::Role`]; this module is not an enforcement
//! point.

use chrono::{DateTime, Utc};

#[derive(Debug, Clone)]
pub struct Permission {
    pub id: u32,
    pub name: String,
    pub guard_name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct Role {
    pub id: u32,
    pub name: String,
    pub guard_name: String,
    pub description: Option<String>,
    pub permission_ids: Vec<u32>,
    pub created_at: DateTime<Utc>,
}
