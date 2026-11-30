use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};

use async_trait::async_trait;
use hmac::{Hmac, Mac};
use reqwest::{Client, Url, redirect::Policy};
use sha2::Sha256;

use crate::{
    application::processing::notifier::JobCompletionNotifier, domain::processing::entities::Job,
    infrastructure::presenters::job_detail,
};

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone)]
pub struct HttpJobCompletionNotifier {
    client: Client,
    default_url: Option<String>,
    secret: Option<String>,
    restrict_targets: bool,
}

impl HttpJobCompletionNotifier {
    pub fn new(
        default_url: Option<String>,
        secret: Option<String>,
        restrict_targets: bool,
    ) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(Policy::none())
            .user_agent("filers-webhook/1")
            .build()
            .unwrap_or_default();
        Self {
            client,
            default_url: default_url.filter(|url| !url.is_empty()),
            secret: secret.filter(|secret| !secret.is_empty()),
            restrict_targets,
        }
    }

    /// In production only send callbacks over HTTPS to public IP addresses.
    /// DNS results are pinned into a per-request client to prevent rebinding
    /// between validation and connection.
    async fn client_for_target(&self, target: &str) -> Result<Client, String> {
        if !self.restrict_targets {
            return Ok(self.client.clone());
        }

        let url = Url::parse(target).map_err(|error| format!("invalid webhook URL: {error}"))?;
        if url.scheme() != "https"
            || url.host().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err("production webhook URLs must be HTTPS public URLs".into());
        }

        let host = url
            .host_str()
            .ok_or_else(|| "webhook URL has no host".to_owned())?;
        let port = url
            .port_or_known_default()
            .ok_or_else(|| "webhook URL has no valid port".to_owned())?;
        let host_ip = host.parse::<IpAddr>();
        let addresses = match host_ip {
            Ok(ip) => vec![SocketAddr::new(ip, port)],
            Err(_) => tokio::net::lookup_host((host, port))
                .await
                .map_err(|error| format!("cannot resolve webhook host: {error}"))?
                .collect::<Vec<_>>(),
        };

        if addresses.is_empty() || addresses.iter().any(|address| !is_public_ip(address.ip())) {
            return Err("webhook host must resolve only to public IP addresses".into());
        }

        let mut builder = Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(Policy::none())
            .no_proxy()
            .user_agent("filers-webhook/1");
        if host_ip.is_err() {
            builder = builder.resolve_to_addrs(host, &addresses);
        }
        builder
            .build()
            .map_err(|error| format!("cannot create webhook client: {error}"))
    }

    pub async fn deliver_payload(
        &self,
        payload: serde_json::Value,
        url: &str,
        event_id: Option<&str>,
    ) -> Result<(), String> {
        let body = serde_json::to_vec(&payload).map_err(|error| error.to_string())?;
        let client = self.client_for_target(url).await?;
        let mut request = client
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

pub async fn validate_webhook_target(target: &str, restrict_targets: bool) -> Result<(), String> {
    let notifier = HttpJobCompletionNotifier::new(None, None, restrict_targets);
    notifier.client_for_target(target).await.map(|_| ())
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_ipv4(ip),
        IpAddr::V6(ip) => is_public_ipv6(ip),
    }
}

fn is_public_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || a == 0
        || a >= 224
        || (a == 100 && (64..=127).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 0 && c == 2)
        || (a == 192 && b == 88 && c == 99)
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113))
}

fn is_public_ipv6(ip: Ipv6Addr) -> bool {
    let segments = ip.segments();
    let global_unicast = segments[0] & 0xe000 == 0x2000;
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        || ip.is_unique_local()
        || ip.is_unicast_link_local()
        || !global_unicast
        || (segments[0] == 0x2001 && segments[1] == 0)
        || (segments[0] == 0x2001 && segments[1] == 0x0db8))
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod target_tests {
    use super::*;

    #[test]
    fn rejects_non_public_ip_ranges() {
        for address in [
            "127.0.0.1",
            "10.0.0.1",
            "169.254.169.254",
            "192.168.1.1",
            "100.64.0.1",
            "::1",
            "fc00::1",
            "fe80::1",
            "2001:db8::1",
        ] {
            assert!(
                !is_public_ip(address.parse().unwrap()),
                "{address} must not be considered public"
            );
        }
    }

    #[test]
    fn accepts_public_ip_ranges() {
        for address in ["8.8.8.8", "1.1.1.1", "2606:4700:4700::1111"] {
            assert!(
                is_public_ip(address.parse().unwrap()),
                "{address} should be considered public"
            );
        }
    }

    #[tokio::test]
    async fn production_policy_rejects_http_and_private_webhook_targets() {
        let notifier = HttpJobCompletionNotifier::new(None, None, true);
        assert!(
            notifier
                .client_for_target("http://example.com/hook")
                .await
                .is_err()
        );
        assert!(
            notifier
                .client_for_target("https://127.0.0.1/hook")
                .await
                .is_err()
        );
        assert!(
            notifier
                .client_for_target("https://localhost/hook")
                .await
                .is_err()
        );
        assert!(
            notifier
                .client_for_target("https://169.254.169.254/latest/meta-data/")
                .await
                .is_err()
        );
    }
}
