# MCP server

Tenders provides a local MCP server over standard input/output (stdio). Search
tools are read-only by default; an optional command can enqueue a catalog sync
when explicitly enabled and separately authorized.

## Architecture

The MCP adapter is a thin infrastructure client. It obtains a client-credentials
token and calls the existing external HTTP API; it does not connect to
PostgreSQL, duplicate tender queries, or bypass the HTTP authorization handlers.
Requests continue through the API handlers, `TenderQueries`, and the configured
tender read repository.

The MCP server exposes:

- `search_tenders` — text, publication-date, and maximum-amount filters.
- `get_tender` — retrieve a tender by its source-namespaced `tender_key`.
- `tender_overview` — catalog totals, activity, and source counts.
- `request_tender_sync` — optionally enqueue a background synchronization.
- `tender_sync_status` — check the status of a job requested by this API client.

Both sync tools are disabled unless `TENDERS_MCP_ENABLE_SYNC=true`. The request
tool uses the existing durable manual-sync queue; it does not run provider
fetches inside the MCP request. Repeated requests while a job is queued/running
return that existing job. Completed jobs are attributed to the API client, not
to a dashboard user.

The catalog contains records already imported by Tenders; it is not a live
query to PLACSP and may not include the full historical archive.

## Configure an API client

In the Tenders administration panel, create a dedicated API client with
`tenders:read`. Do not use a service API key or a client with broad
administrative scopes; configure a reasonable per-client request limit.
Store the generated client ID and secret in the MCP host's protected
environment/secret store; the secret is shown only once. Do not commit agent
configuration files containing these credentials.

For read-only use, grant only `tenders:read` and leave sync disabled. To enable
manual synchronization, additionally grant the dedicated `tenders:sync` scope
and set `TENDERS_MCP_ENABLE_SYNC=true` in the MCP process environment. The API
still enforces `tenders:sync` on both enqueue and status endpoints; the MCP
environment flag is an additional host-side opt-in, not an authorization
substitute.

## Build and configure

Build the `server` executable:

```bash
cd backend
cargo build --release --bin server
```

Configure the MCP-compatible agent to run the executable with the `mcp`
subcommand. Example configuration:

```json
{
  "mcpServers": {
    "tenders": {
      "command": "/absolute/path/to/tenders/backend/target/release/server",
      "args": ["mcp"],
      "env": {
        "TENDERS_API_URL": "https://your-tenders-host",
        "TENDERS_CLIENT_ID": "cli_...",
        "TENDERS_CLIENT_SECRET": "..."
      }
    }
  }
}
```

For sync-enabled use, add `"TENDERS_MCP_ENABLE_SYNC": "true"` to the MCP
server's `env` object above. Omit it for read-only access.

`TENDERS_API_URL` defaults to `http://localhost:8085` for local Compose
development. Set it to the deployed Tenders origin when connecting to another
instance, and use HTTPS outside localhost. The process writes MCP protocol
messages only to stdout; diagnostics go to stderr.

## Authentication and lifecycle

The MCP process exchanges the configured client credentials at
`POST /api/ext/auth/token`, keeps the access token in memory, and reacquires one
when it expires. Each tool call uses the existing bearer-protected
`/api/v1/tenders` endpoints, so Tenders enforces the client's active status,
`tenders:read` scope, rate limit, and usage accounting. Sync uses
`POST /api/v1/tender-sync/run` and `GET /api/v1/tender-sync/jobs/{id}` with the
separate `tenders:sync` scope and client-owned job status. Revoke or rotate the
API client in Tenders to end access.

The MCP process runs locally under the agent and exits when the agent closes
its stdio connection. It does not expose a new network listener.
