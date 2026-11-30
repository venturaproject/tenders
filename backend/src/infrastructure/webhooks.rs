use std::time::Duration;

use async_trait::async_trait;
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::{
    application::processing::notifier::JobCompletionNotifier, domain::processing::entities::Job,
    infrastructure::presenters::job_detail,
};

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone)]
pub struct HttpJobCompletionNotifier {
    client: reqwest::Client,
    default_url: Option<String>,
    secret: Option<String>,
}

impl HttpJobCompletionNotifier {
    pub fn new(default_url: Option<String>, secret: Option<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent("filers-webhook/1")
            .build()
            .unwrap_or_default();
        Self {
            client,
            default_url: default_url.filter(|url| !url.is_empty()),
            secret: secret.filter(|secret| !secret.is_empty()),
        }
    }

    pub async fn deliver_payload(
        &self,
        payload: serde_json::Value,
        url: &str,
        event_id: Option<&str>,
    ) -> Result<(), String> {
        let body = serde_json::to_vec(&payload).map_err(|error| error.to_string())?;
        let mut request = self
            .client
            .post(url)
            .header("content-type", "application/json")
            .header("x-filers-event", "job.completed");
        if let Some(event_id) = event_id {
            request = request.header("idempotency-key", event_id);
        }
        if let Some(secret) = &self.secret
            && let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes())
        {
            mac.update(&body);
            request = request.header(
                "x-filers-signature",
                format!("sha256={}", hex(&mac.finalize().into_bytes())),
            );
        }
        let response = request
            .body(body)
            .send()
            .await
            .map_err(|error| error.to_string())?;
        if !response.status().is_success() {
            return Err(format!("webhook returned {}", response.status()));
        }
        Ok(())
    }
}

#[async_trait]
impl JobCompletionNotifier for HttpJobCompletionNotifier {
    fn target_url(&self, override_url: Option<&str>) -> Option<String> {
        override_url
            .map(str::to_owned)
            .or_else(|| self.default_url.clone())
    }

    async fn job_completed(&self, job: &Job, override_url: Option<&str>) {
        let Some(url) = self.target_url(override_url) else {
            return;
        };
        let payload = serde_json::json!({
            "event": "job.completed",
            "job": job_detail(job),
        });
        match self
            .deliver_payload(payload, &url, Some(&job.id.to_string()))
            .await
        {
            Ok(()) => {
                tracing::debug!(job_id = %job.id, "webhook delivered");
            }
            Err(error) => tracing::warn!(job_id = %job.id, %error, "webhook delivery failed"),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}
