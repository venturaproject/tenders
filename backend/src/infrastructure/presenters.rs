//! Infrastructure projections for HTTP and outbound webhook contracts. Domain
//! entities deliberately do not know external payload shapes.

use serde_json::{Value, json};

use crate::domain::{
    api_client::entities::ApiClient,
    auth::entities::User,
    processing::entities::{Job, JobStatus},
    rbac::entities::{Permission, Role},
};

pub fn user_public(user: &User) -> Value {
    json!({
        "id": user.id,
        "name": user.name,
        "username": user.username.clone().unwrap_or_else(|| user.email.clone()),
        "email": user.email,
        "role": user.role.as_str(),
        "avatar": user.avatar,
        "permissions": user.effective_permissions(),
        "roles": user.roles(),
    })
}

pub fn user_admin(user: &User, role_id_by_name: &dyn Fn(&str) -> Option<u32>) -> Value {
    let roles: Vec<Value> = user
        .roles()
        .into_iter()
        .map(|name| json!({ "id": role_id_by_name(&name), "name": name }))
        .collect();
    let created = crate::time_utils::format_rfc3339(user.created_at);
    json!({
        "id": user.id,
        "name": user.name,
        "username": user.username,
        "email": user.email,
        "status": user.status.as_str(),
        "role": user.roles().first().cloned().unwrap_or_default(),
        "roles": roles,
        "avatar": user.avatar,
        "last_activity": null,
        "lastActivity": null,
        "created_at": created,
        "createdAt": created,
    })
}

pub fn api_client(client: &ApiClient) -> Value {
    json!({
        "id": client.id,
        "name": client.name,
        "client_id": client.client_id,
        "scopes": client.scopes,
        "active": client.active,
        "rate_limit": client.rate_limit.map(|limit| limit.to_raw()),
        "monthly_page_quota": client.monthly_page_quota,
        "monthly_ai_token_quota": client.monthly_ai_token_quota,
        "last_used_at": client.last_used_at.map(crate::time_utils::format_rfc3339),
        "created_at": crate::time_utils::format_rfc3339(client.created_at),
    })
}

pub fn permission(permission: &Permission) -> Value {
    let created = crate::time_utils::format_rfc3339(permission.created_at);
    json!({
        "id": permission.id,
        "name": permission.name,
        "guard_name": permission.guard_name,
        "description": permission.description,
        "created_at": created,
        "createdAt": created,
    })
}

pub fn role(role: &Role, permissions: &[Permission], users_count: usize) -> Value {
    let created = crate::time_utils::format_rfc3339(role.created_at);
    let permissions: Vec<Value> = permissions.iter().map(permission).collect();
    json!({
        "id": role.id,
        "name": role.name,
        "guard_name": role.guard_name,
        "description": role.description,
        "permissions": permissions,
        "permission_ids": role.permission_ids,
        "permissions_count": permissions.len(),
        "users_count": users_count,
        "created_at": created,
        "createdAt": created,
    })
}

pub fn job_summary(job: &Job) -> Value {
    json!({
        "id": job.id,
        "status": job.status,
        "kind": job.kind.as_str(),
        "operation": job.operation,
        "origin": job.origin.as_str(),
        "actor": job.actor,
        "label": job.label,
        "files_total": job.files_total,
        "files_processed": job.files_processed,
        "files_failed": job.files_failed,
        "total_rows": job.total_rows(),
        "duration_ms": job.duration_ms(),
        "created_at": crate::time_utils::format_rfc3339(job.created_at),
        "completed_at": job.completed_at.map(crate::time_utils::format_rfc3339),
        "error": job.error,
    })
}

pub fn job_detail(job: &Job) -> Value {
    let mut value = job_summary(job);
    value["results"] = serde_json::to_value(&job.results).unwrap_or_default();
    value
}

pub fn job_stats(jobs: &[Job]) -> Value {
    let count = |status: JobStatus| jobs.iter().filter(|job| job.status == status).count();
    let durations: Vec<i64> = jobs.iter().filter_map(Job::duration_ms).collect();
    let average_ms = if durations.is_empty() {
        0
    } else {
        durations.iter().sum::<i64>() / durations.len() as i64
    };
    json!({
        "pending": count(JobStatus::Pending),
        "running": count(JobStatus::Running),
        "completed": count(JobStatus::Completed),
        "failed": count(JobStatus::Failed),
        "avg_ms": average_ms,
    })
}
