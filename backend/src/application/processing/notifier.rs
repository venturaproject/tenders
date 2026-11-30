//! Application port for job-completion side effects.

use async_trait::async_trait;

use crate::domain::processing::entities::Job;

#[async_trait]
pub trait JobCompletionNotifier: Send + Sync {
    fn target_url(&self, override_url: Option<&str>) -> Option<String> {
        override_url.map(str::to_owned)
    }
    async fn job_completed(&self, job: &Job, override_url: Option<&str>);
}

#[derive(Default)]
pub struct NoopJobCompletionNotifier;

#[async_trait]
impl JobCompletionNotifier for NoopJobCompletionNotifier {
    async fn job_completed(&self, _job: &Job, _override_url: Option<&str>) {}
}
