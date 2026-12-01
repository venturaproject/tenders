# Tenders

<p align="center">
  <a href="https://venturaproject.github.io/tenders/">
    <img src="doc/header-public.png" alt="Tenders — Public Procurement Intelligence" width="100%">
  </a>
</p>

[![GitHub Pages](https://img.shields.io/badge/GitHub%20Pages-live-09c9eb?style=flat-square)](https://venturaproject.github.io/tenders/)
[![OpenAPI](https://img.shields.io/badge/API-OpenAPI-1bd9c2?style=flat-square)](doc/api.md)
[![License: AGPL v3](https://img.shields.io/badge/License-AGPLv3-blue.svg)](LICENSE)

Tenders is a workspace for discovering Spanish public-sector technology tenders.
It combines a Rust API, a React administration panel, and Docker-based
development and production environments.

## Contents

- [Technology stack](#stack)
- [Architecture and project structure](#architecture-and-project-structure)
- [Features and product scope](#features-and-product-scope)
- [Installation and development](#installation-and-development)
  - [Requirements](#requirements)
  - [Quick start](#quick-start)
  - [Configuration](#configuration)
- [Demo](#demo)
- [API](#api)
- [MCP integration](#mcp-integration)
- [Documentation](#documentation)
- [Status and security notes](#status-and-security-notes)
- [License](#license)

## Stack

- **Backend:** Rust API and PostgreSQL.
- **Frontend:** React and Vite administration panel.
- **Development and deployment:** Docker Compose, with Nginx and TLS for the
  production stack.

## Architecture and project structure

- `frontend/` — React/Vite administration panel.
- `backend/` — Rust API and official Atom feed synchronization.
- `infrastructure/` — Dockerfiles and Nginx configuration.
- `compose.dev.yml` / `compose.prod.yml` — development and production stacks.

See the [architecture guide](doc/architecture.md) for component boundaries and
request flows.

## Features and product scope

- Imports Atom/CODICE notices from the two official PLACSP feed families:
  hosted profiles and aggregated platforms.
- Stores synchronized tender records in PostgreSQL while preserving their
  source, original identifier, and detail URL when available.
- Provides an authenticated React administration panel backed by a Rust API.
- Exposes the stored catalog to external clients through OAuth client
  credentials.
- Provides a local MCP adapter for compatible AI agents, with optional,
  separately authorized tender synchronization.
- Includes Docker-based development and production environments.

## Requirements

- Docker

## Installation and development

### Quick start

Clone the repository, create a local environment file, and start the development
stack:

```bash
git clone https://github.com/venturaproject/tenders.git
cd tenders
cp .env.example .env
docker compose -f compose.dev.yml up --build
```

Open [http://localhost:8085](http://localhost:8085) and sign in with the
development account configured in `.env`.

Stop the stack with:

```bash
docker compose -f compose.dev.yml down
```

PostgreSQL data persists in a Docker volume. PostgreSQL and Redis are not
exposed to the host by the development stack.

### Configuration

Review `.env.example` and update `.env` for your environment. Do not use
development credentials in a public deployment. `compose.prod.yml` describes a
production stack behind Nginx and TLS; review all credentials, environment
variables, and security settings before exposing it.

## Status and security notes

The catalog contains records imported by this application; the API does not
query third-party services in real time, and the complete PLACSP historical
archive is not necessarily imported. Review the
[operations and security guide](doc/operations.md) before deploying publicly.

## Demo

<p align="center">
  <video src="https://github.com/venturaproject/tenders/raw/refs/heads/main/doc/demo-web.mp4" controls preload="metadata" width="100%">
    <a href="https://github.com/venturaproject/tenders/blob/main/doc/demo-web.mp4">Watch or download the Tenders demo</a>
  </video>
</p>

The [original capture](doc/demo.mp4) is also included. If your Markdown viewer
does not support embedded video, [watch or download the web-compatible demo](doc/demo-web.mp4).

## API

External clients can access the stored catalog with OAuth client credentials
and the `tenders:read` scope. Available endpoints include:

- `GET /api/v1/tenders` — paginated search, with `published_on`,
  `published_from`, `published_to`, `max_amount`, and `q` filters.
- `GET /api/v1/tenders/{tender_key}` — tender details using the stable
  `source:source_id` key.
- `GET /api/v1/tenders/overview` — catalog totals and source breakdown.

When enabled, the interactive API references are available at
[`/api/docs`](http://localhost:8085/api/docs) (Scalar),
[`/api/swagger`](http://localhost:8085/api/swagger) (Swagger UI), and
[`/api/openapi.json`](http://localhost:8085/api/openapi.json). API docs are
disabled in production by default and controlled with `ENABLE_API_DOCS`.
See the [external API guide](doc/api.md) for authentication and endpoint details.

## MCP integration

Connect an MCP-compatible agent through the local `server mcp` stdio adapter.
It reuses the authenticated Tenders API and exposes:

- `search_tenders`, `get_tender`, and `tender_overview` for catalog queries.
- `request_tender_sync` and `tender_sync_status` for optional background sync.

Create a dedicated OAuth API client with `tenders:read` for queries. To allow
synchronization, also grant `tenders:sync` and set
`TENDERS_MCP_ENABLE_SYNC=true` in the agent's MCP server environment. Sync
requests are queued; they do not run inside the MCP request. Keep the client
secret in the agent's protected environment/secret store, not in committed
configuration.

See the [MCP setup guide](doc/mcp.md) for configuration examples, build
instructions, and security details.

## Documentation

- [Technical documentation index](doc/README.md) — architecture, design
  principles, backend, frontend, and operations.
- [System architecture](doc/architecture.md)
- [Backend](doc/backend.md)
- [Frontend](doc/frontend.md)
- [Operations and security](doc/operations.md)
- [External API guide](doc/api.md)
- [MCP server](doc/mcp.md)

## License

Tenders is licensed under the [GNU Affero General Public License v3.0](LICENSE).
