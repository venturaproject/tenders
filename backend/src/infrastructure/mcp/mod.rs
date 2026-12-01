//! Local stdio MCP adapter for the public Tenders API.
//!
//! The MCP process intentionally calls the existing HTTP API rather than
//! opening repositories itself. Authentication, query handlers, application
//! query/command use cases, and persistence therefore remain on the existing
//! path.

mod api_client;
mod server;

use anyhow::{Context, bail};
use rmcp::ServiceExt;
use std::env;

pub async fn run_stdio_from_env() -> anyhow::Result<()> {
    let api_url =
        env::var("TENDERS_API_URL").unwrap_or_else(|_| "http://localhost:8085".to_owned());
    let client_id =
        env::var("TENDERS_CLIENT_ID").context("TENDERS_CLIENT_ID must be configured")?;
    let client_secret =
        env::var("TENDERS_CLIENT_SECRET").context("TENDERS_CLIENT_SECRET must be configured")?;
    if client_id.trim().is_empty() || client_secret.trim().is_empty() {
        bail!("TENDERS_CLIENT_ID and TENDERS_CLIENT_SECRET must not be empty");
    }

    let api = api_client::TendersApiClient::new(api_url, client_id, client_secret)?;
    let sync_enabled = env::var("TENDERS_MCP_ENABLE_SYNC")
        .is_ok_and(|value| value.eq_ignore_ascii_case("true") || value == "1");
    let server = server::TendersMcpServer::new(api, sync_enabled)
        .serve(rmcp::transport::stdio())
        .await
        .context("MCP protocol startup failed")?;
    server
        .waiting()
        .await
        .context("MCP protocol session ended with an error")?;
    Ok(())
}
