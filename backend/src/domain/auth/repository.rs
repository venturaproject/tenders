use async_trait::async_trait;
use uuid::Uuid;

use super::entities::{Session, User};
use crate::core::errors::CoreResult;

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn list(&self) -> CoreResult<Vec<User>>;
    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<User>>;
    async fn find_by_email(&self, email: &str) -> CoreResult<Option<User>>;
    async fn find_by_api_key(&self, api_key: &str) -> CoreResult<Option<User>>;
    async fn create(&self, user: User) -> CoreResult<()>;
    async fn update(&self, user: User) -> CoreResult<()>;
    async fn delete(&self, id: Uuid) -> CoreResult<()>;
}

#[async_trait]
pub trait SessionRepository: Send + Sync {
    async fn create(&self, session: Session) -> CoreResult<()>;
    async fn find(&self, token: &str) -> CoreResult<Option<Session>>;
    async fn delete(&self, token: &str) -> CoreResult<()>;
    /// Drop every session for a user — on password change, suspend, or delete.
    async fn delete_for_user(&self, user_id: Uuid) -> CoreResult<()>;
}
