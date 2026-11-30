# Tenders system architecture

## At a glance

Tenders is a Rust HTTP service and a single-page React application. Nginx is the
edge entrypoint in both Docker Compose environments. PostgreSQL stores users,
tenders, saved searches, alerts, and sync history; Redis optionally shares
per-IP rate-limit state across API processes.

```text
Browser / external API client
             │
             ▼
       Nginx :80/:443
        ┌────┴───────────────┐
        │                    │
        │ /                  │ /api/*, /health*
        ▼                    ▼
 React SPA / Vite       Axum API (:8000)
                             │
                  ┌──────────┼──────────┐
                  ▼          ▼          ▼
               Postgres    Redis    Local uploads
              (optional) (optional) (batch/results)
```

In development, Nginx proxies `/` to Vite (including HMR) and `/api` and health
routes to the Rust service. In production, Nginx serves the built SPA and
proxies API traffic. Only Nginx publishes host ports in the production Compose
stack.

## Backend boundaries

The intended dependency direction is inward:

```text
infrastructure ──► application ──► domain
       │                 │
       └── adapters implement ports defined inward
```

The backend is organized into domain/application/infrastructure modules:

- **Domain** — business concepts, invariants, value objects, and ports. It must
  not depend on Axum, SQLx, HTTP clients, or UI representations.
- **Application** — use cases that coordinate domain behavior through ports;
  it owns orchestration, not transport or persistence mechanics.
- **Infrastructure** — Axum routes/handlers/middleware and the in-memory and
  Postgres/source-provider adapters.
- **Bootstrap** — reads configuration, constructs adapters and use cases, and
  creates the router. It is the composition root.

See [design principles](design-principles.md) for mandatory layer rules and the
current gap list. The tender context is a bounded context: feed providers map
their source records into a canonical tender representation; source identity,
official title, source label, and official notice URL remain provenance data.

## Request and file-processing flow

1. Nginx forwards the request to Axum. The API applies body limits, CORS,
   security headers, tracing, rate limiting, and endpoint-specific auth.
2. The handler validates the caller and multipart/file metadata, then invokes
   the application service.
3. The processing service identifies the file format and dispatches CSV or
   spreadsheet input to its parser. Spreadsheet parsing uses `calamine`; the
   streaming count path uses `quick-xml`. Limits guard upload size, uncompressed
   archive size, and maximum cells.
4. Operations can profile, validate, transform, convert, diff, or compose a
   pipeline. Results are returned as JSON or as a generated download.
5. Batch work records job status/history, writes result artifacts below
   `BATCH_BASE_DIR`, and can send a signed completion webhook.

PDF inspection and page operations use `lopdf`. OCR and PDF-to-JSON extraction
are optional external-model integrations: content leaves the service only when
the feature is configured and invoked. The trust boundary is described in
[operations and security](operations.md).

## Identity and access paths

The API supports distinct caller types:

- Static service keys for trusted integrations.
- OAuth2 client-credentials tokens for managed external API clients. Scopes,
  rate limits, page quotas, and AI-token quotas are client-specific.
- Browser sessions for the administration UI. Cookie-authenticated write
  requests use CSRF protection; administrative APIs enforce roles/permissions.

The frontend consumes the admin/session API. It does not replace server-side
authorization: UI route guards are for navigation and usability, while the API
is the security boundary.

## Persistence model

| Data | Adapter without Postgres | Adapter with Postgres |
| --- | --- | --- |
| Users and sessions | Process memory | Durable records |
| API clients and client tokens | Process memory | Durable records |
| Jobs and processing history | Process memory | Durable records and retention |
| Roles and permissions | Seeded in-memory catalogue | Seeded/editable SQL catalogue |
| Rate-limit counters | Process-local | Redis-shared when configured |
| Batch input/results | Filesystem | Filesystem/volume (not stored in SQL) |
| Tenders, saved searches, alerts, sync history | Not available | PostgreSQL |

SQL migrations live in `backend/migrations/` and run on startup when Postgres is
enabled. A restart in memory mode loses in-memory data. Batch artifacts must be
backed up separately if they need to survive container recreation.

## Design constraints

- Preserve the dependency direction in
  [design principles](design-principles.md); handlers are transport adapters,
  not use cases or repositories.
- Tender ingestion adapters must preserve upstream IDs, source identity, source
  display name, and official detail URLs. Never manufacture tender facts or
  replace official titles with generated summaries.
- Session tokens remain in HttpOnly cookies and must never be exposed to
  JavaScript or local storage.
- CPU- and memory-intensive file work must respect configured limits and avoid
  unbounded materialization where streaming is available.
- In-memory mode is useful for local runs and tests, but is not durable and
  does not share state across API replicas.
- External model integrations are opt-in and must be treated as third-party
  data disclosure, not as an internal-only processing step.
