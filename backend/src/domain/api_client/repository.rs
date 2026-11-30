use async_trait::async_trait;
use uuid::Uuid;

use super::entities::{ApiClient, ClientToken, RefreshOutcome};
use crate::core::errors::CoreResult;

/// A read-modify-write applied to one client. Runs under the store's per-entry
/// lock so concurrent calls for the same client serialise — the closure returns
/// `Err` to reject the request (rate limit / quota) without persisting.
pub type ClientMutation<'a> = Box<dyn FnOnce(&mut ApiClient) -> CoreResult<()> + Send + 'a>;

#[async_trait]
pub trait ApiClientRepository: Send + Sync {
    async fn list(&self) -> CoreResult<Vec<ApiClient>>;
    async fn find(&self, id: Uuid) -> CoreResult<Option<ApiClient>>;
    async fn find_by_client_id(&self, client_id: &str) -> CoreResult<Option<ApiClient>>;
    async fn create(&self, client: ApiClient) -> CoreResult<()>;
    /// Full replace (the service read-modifies-writes).
    async fn save(&self, client: ApiClient) -> CoreResult<()>;
    /// Atomic read-modify-write. On `Ok` the mutated client is persisted and
    /// returned; on `Err` nothing is written and the error propagates.
    async fn mutate(&self, id: Uuid, f: ClientMutation<'_>) -> CoreResult<ApiClient>;
}

#[async_trait]
pub trait ClientTokenRepository: Send + Sync {
    async fn create(&self, token: ClientToken) -> CoreResult<()>;
    async fn find_by_access_hash(&self, hash: &str) -> CoreResult<Option<ClientToken>>;
    /// Atomically spend a refresh token. Marks it consumed on success; flags a
    /// second use of an already-consumed token as [`RefreshOutcome::Reused`].
    async fn consume_refresh(&self, hash: &str) -> CoreResult<RefreshOutcome>;
    /// Drop every token belonging to a client (on rotate / revoke / reuse).
    async fn delete_for_client(&self, client_id: Uuid) -> CoreResult<()>;
}
