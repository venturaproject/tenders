use async_trait::async_trait;

use super::entities::{Permission, Role};
use crate::core::errors::CoreResult;

pub struct NewPermission {
    pub name: String,
    pub guard_name: String,
    pub description: Option<String>,
}

pub struct PermissionPatch {
    pub name: Option<String>,
    pub description: Option<String>,
}

#[async_trait]
pub trait PermissionRepository: Send + Sync {
    async fn list(&self) -> CoreResult<Vec<Permission>>;
    async fn find(&self, id: u32) -> CoreResult<Option<Permission>>;
    async fn find_by_name(&self, name: &str) -> CoreResult<Option<Permission>>;
    async fn create(&self, input: NewPermission) -> CoreResult<Permission>;
    async fn update(&self, id: u32, patch: PermissionPatch) -> CoreResult<Permission>;
    async fn delete(&self, id: u32) -> CoreResult<()>;
}

pub struct NewRole {
    pub name: String,
    pub guard_name: String,
    pub description: Option<String>,
    pub permission_ids: Vec<u32>,
}

pub struct RolePatch {
    pub name: Option<String>,
    pub description: Option<String>,
    pub permission_ids: Option<Vec<u32>>,
}

#[async_trait]
pub trait RoleRepository: Send + Sync {
    async fn list(&self) -> CoreResult<Vec<Role>>;
    async fn find(&self, id: u32) -> CoreResult<Option<Role>>;
    async fn find_by_name(&self, name: &str) -> CoreResult<Option<Role>>;
    async fn create(&self, input: NewRole) -> CoreResult<Role>;
    async fn update(&self, id: u32, patch: RolePatch) -> CoreResult<Role>;
    async fn delete(&self, id: u32) -> CoreResult<()>;
}
