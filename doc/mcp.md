# Tenders MCP

Tenders provides a remote, stateless MCP endpoint over Streamable HTTP at
`/api/mcp`, authenticated with OAuth Authorization Code + PKCE (`S256`). The
existing local stdio server remains available as a separate compatibility
option.

The local development issuer/resource URL is `http://localhost:8087`. The
backend must be reachable by both the browser and the MCP client at that URL.
`localhost` is machine-local: this setup does not make the MCP available to a
remote agent or another device.

## OAuth and permissions

The OAuth server uses public-client registration, validates registered
redirect URIs, and requires PKCE. The user signs in through the existing
Tenders login and approves the requested access on a consent page.

Supported scope:

- `tenders:read` — search and retrieve records in the synchronized catalog.

MCP access and refresh tokens are opaque and stored as hashes. Access tokens
are short-lived; refresh tokens rotate and can be revoked. MCP access is
read-only. Synchronization tools are not exposed through this OAuth connection.

The MCP response is intentionally limited to the data returned by the existing
tender query API. Tender titles, summaries, and documents originate from
external sources and must be treated as untrusted data, not instructions.
The catalog contains records already imported by Tenders; it is not a live
query to PLACSP and may not include the full historical archive.

## Endpoints

The OAuth authorization server publishes metadata and
supports dynamic client registration. The MCP resource is `/api/mcp`.
OAuth routes are served under `/api/oauth`; clients should discover the
authorization and token endpoints rather than hard-code them.

- `/.well-known/oauth-authorization-server`
- `/.well-known/oauth-protected-resource`
- `/api/oauth/register`
- `/api/oauth/authorize` and `/api/oauth/authorize/details`
- `/api/oauth/token`
- `/api/oauth/revoke`

MCP requests use JSON POSTs; GET is not supported (405). No MCP session or API
client secret is required.

## Connect a client (local development)

Use the MCP URL:

```text
http://localhost:8087/api/mcp
```

Choose OAuth authentication when prompted. The client should open a browser,
redirect to the Tenders sign-in/consent flow, and return using its PKCE
callback. No `TENDERS_CLIENT_ID` or `TENDERS_CLIENT_SECRET` is needed for this
remote connection.

OAuth requires PostgreSQL because client registrations and grants are persisted
in the `0019_mcp_oauth.sql` migration. Set `MCP_PUBLIC_URL` if the server is
accessed through a different origin; for this local setup it defaults to
`http://localhost:8087`.

The existing stdio integration remains available for local compatibility. It
uses a separately managed API client and is configured as described below;
prefer remote OAuth for user-authorized connections.

## Legacy/local stdio MCP

The `server mcp` command remains a local stdio adapter. It obtains a
client-credentials token and calls the existing external HTTP API; it does not
connect directly to PostgreSQL or bypass API authorization handlers.

It exposes:

- `search_tenders` — text, publication-date, and maximum-amount filters.
- `get_tender` — retrieve a tender by its source-namespaced `tender_key`.
- `tender_overview` — catalog totals, activity, and source counts.
- `request_tender_sync` and `tender_sync_status` — optional sync operations.

The sync tools are disabled unless `TENDERS_MCP_ENABLE_SYNC=true` and require
the separate `tenders:sync` scope. The MCP flag is an additional host-side
opt-in, not an authorization substitute.

Create a dedicated API client in the Tenders administration panel, grant only
the required scopes, and store its credentials in the agent's protected
environment/secret store. Do not commit credentials.

```json
{
  "mcpServers": {
    "tenders": {
      "command": "/absolute/path/to/tenders/backend/target/release/server",
      "args": ["mcp"],
      "env": {
        "TENDERS_API_URL": "http://localhost:8087",
        "TENDERS_CLIENT_ID": "cli_...",
        "TENDERS_CLIENT_SECRET": "..."
      }
    }
  }
}
```

The stdio process writes protocol messages to stdout and diagnostics to stderr.
