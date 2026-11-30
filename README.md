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

## Current status

The backend imports Atom/CODICE notices from the two official PLACSP feed
families (hosted profiles and aggregated platforms), preserves source
provenance, and stores synchronized records in PostgreSQL. The panel provides
authenticated access to the application.

External consumers can read the stored catalog through OAuth client credentials
using the `tenders:read` scope:

- `GET /api/v1/tenders` — paginated search, with `published_on`,
  `published_from`, `published_to`, `max_amount`, and `q` filters.
- `GET /api/v1/tenders/{tender_key}` — record detail using the stable
  `source:source_id` key.
- `GET /api/v1/tenders/overview` — catalog totals and source breakdown.

The API serves records already stored by this application. It does not query
licit.es in real time, and the complete PLACSP historical archive is not
necessarily imported. Records retain their official source, original identifier,
and detail URL when available.

## Product demo

<p align="center">
  <video src="https://github.com/venturaproject/tenders/raw/refs/heads/main/doc/demo-web.mp4" controls preload="metadata" width="100%">
    <a href="https://github.com/venturaproject/tenders/blob/main/doc/demo-web.mp4">Watch or download the Tenders demo</a>
  </video>
</p>

The original capture is also included at [`doc/demo.mp4`](doc/demo.mp4). If the video player is unavailable in your Markdown viewer, [watch or download the web-compatible demo](doc/demo-web.mp4).

### API documentation

When enabled, the interactive API references are available at:

- [`/api/docs`](http://localhost:8085/api/docs) — Scalar, the recommended modern
  documentation and request client.
- [`/api/swagger`](http://localhost:8085/api/swagger) — Swagger UI.
- [`/api/openapi.json`](http://localhost:8085/api/openapi.json) — OpenAPI
  specification for tools and client generation.

API docs are disabled in production by default and can be controlled with
`ENABLE_API_DOCS`. See the [external API guide](doc/api.md) for authentication,
endpoints, and links to related architecture and security guidance.

## Development

### Quick start

Requires Docker and Docker Compose:

```bash
cp .env.example .env
docker compose -f compose.dev.yml up --build
```

Open [http://localhost:8085](http://localhost:8085) and sign in with the
development account configured in `.env`. PostgreSQL and Redis are not exposed
to the host. Stop the environment with:

```bash
docker compose -f compose.dev.yml down
```

PostgreSQL data persists in a Docker volume. `compose.prod.yml` describes a
production deployment behind Nginx and TLS. Replace credentials and review the
environment variables before exposing it.

## Documentation

- [External API guide](doc/api.md) — OAuth access, tender endpoints, interactive
  docs, and related documentation.
- [Technical documentation index](doc/README.md) — architecture, design
  principles, backend, frontend, and operations.
- [Operations and security](doc/operations.md) — deployment configuration,
  security boundaries, and maintenance.

## Repository layout

- `frontend/` — React/Vite administration panel.
- `backend/` — Rust API and official Atom feed synchronization.
- `infrastructure/` — Dockerfiles and Nginx configuration.
- `compose.dev.yml` / `compose.prod.yml` — development and production stacks.

## Planned work

1. Add official procurement source filters for date, CPV, territory, and
   estimated value.
2. Persist tender records and trace them to source notices and documents.
3. Download and extract tender documents, including OCR for scanned files.
4. Produce structured analysis with citations and source page references.
5. Add result views, tender details, alerts, and export.
