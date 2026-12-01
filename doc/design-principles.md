# Design principles: DDD and Clean Architecture

This document is the review standard for backend changes in Tenders. It records
both the target architecture and known gaps in the current implementation. Do not
describe a boundary as enforced until code and tests enforce it.

## Dependency rule

Dependencies point inward:

```text
HTTP / database / PLACSP / queue adapters
                  │
                  ▼
          application use cases
                  │
                  ▼
       domain model and invariants
```

- **Domain** owns business language, entities/aggregates, value objects,
  invariants, domain policies, and stable ports needed by the domain.
- **Application** owns use cases, transaction boundaries, authorization
  orchestration, and coordination of ports. It does not own SQL or HTTP.
- **Infrastructure** owns frameworks, persistence, provider protocols, queues,
  serialization, and mapping to/from transport schemas.
- **Bootstrap** is the composition root: it selects concrete adapters and wires
  them to inward-facing ports.
- A dependency in the wrong direction is corrected with a port and an adapter;
  do not move business rules into a handler to avoid creating the port.

Avoid a generic `shared` layer that accumulates unrelated domain concepts.
Modules should follow bounded contexts and use the vocabulary of that context.

## Repository pattern

Use repositories to load and save **domain aggregates**, not as generic wrappers
around every SQL statement.

- Define a repository port inward (normally in the owning domain module) in
  terms of domain identifiers and aggregates. Do not expose SQLx rows,
  `PgPool`, JSONB, or table names through the port.
- Implement the port in infrastructure (`postgres/`, `memory/`, or another
  adapter). Keep mapping between persistence records and domain objects there.
- Put aggregate invariants and consistency decisions in the domain/application
  layer, not in repository implementations.
- Keep writes for one aggregate within an explicit application transaction.
  Repositories may participate in a unit of work/transaction supplied by the
  application boundary.
- Do not create one repository per table or a generic CRUD repository by
  default. Read-only projections and simple reference data may use focused
  query ports instead.
- Preserve behavior between in-memory and Postgres adapters where both are
  supported; test adapters against the same contract.

For Tenders, a tender aggregate/repository should own canonical tender identity
and provenance. Saved searches, notification state, and synchronization runs
have their own lifecycle and should not be hidden inside a generic tender
repository.

## CQRS

CQRS means separating command/write behavior from query/read behavior where
their requirements differ. It does **not** require event sourcing, separate
databases, or a message broker.

- Commands express intent (`SaveSearch`, `MarkNotificationRead`,
  `ImportTenders`), validate invariants, and change state through the domain.
- Queries return purpose-built read models and do not mutate state.
- Query handlers may use optimized SQL projections for filtering, sorting,
  pagination, dashboard aggregates, and exports. They must remain behind an
  application query port/use case; SQL belongs in the infrastructure adapter.
- Do not load whole tables into memory and filter them in application code when
  the database can safely filter and paginate.
- Start with one database and a clear read/write boundary. Split storage or add
  asynchronous projections only when scale, isolation, or read-model complexity
  justifies the consistency and operational costs.
- Make eventual consistency explicit in the API/UI if asynchronous projections
  are introduced.

Tender search, dashboard metrics, and export are read use cases with different
projection needs; saved-search and notification changes are commands. Keeping
their read models separate from write aggregates is appropriate without
introducing event sourcing.

## Inbox and outbox

Use these patterns to make message handling and side effects reliable across
database and messaging boundaries.

### Inbox

- Use an inbox when consuming at-least-once provider messages, queue deliveries,
  or webhooks that may be retried.
- Persist a stable message/provider identity with a unique constraint and
  processing state in the same transaction as the resulting domain change.
- A duplicate delivery must be recognized and acknowledged without applying
  the business effect twice. Define retryable versus permanently rejected
  failures.
- Do not add an inbox table to ordinary pull-based HTTP requests unless there is
  a durable message identity and redelivery problem to solve.

### Outbox

- Use an outbox when a committed state change must trigger an external or
  asynchronous side effect (queue publication, email, webhook, or another
  service). Write the domain state and outbox record in the **same database
  transaction**.
- A separate relay publishes pending records, retries transient failures, and
  marks delivery only after success. Delivery is at-least-once; consumers must
  be idempotent.
- Store event type, schema/version, aggregate identity, occurrence time,
  payload, attempt count, and delivery/error state. Bound retries and provide
  monitoring and a safe replay/dead-letter process.
- Never hold a database transaction open while making a network call.
- Do not claim exactly-once delivery across systems; use durable intent plus
  idempotency.

Current tender sync uses an hourly pull and idempotent upserts. New tender
notifications are inserted in the same PostgreSQL transaction as tender
updates, which is sufficient for the current in-database effect. Introduce an
outbox before dispatching email/webhooks/queue events. Introduce an inbox if
providers or external systems later push messages or retries need durable
deduplication.

## Tender source adapter contract

- Each source adapter translates its external schema into a canonical tender
  model. Provider-specific field names and parsing rules stop at that boundary.
- Preserve the upstream source key, stable source record identity, official
  source name, original title, and official notice URL. Never fabricate
  descriptions or replace published tender titles.
- Source ingestion must be idempotent. Identity and deduplication semantics
  must be explicit before a new provider with a different identifier scheme is
  enabled.
- One provider failure must be observable and must not silently report a
  complete sync. Partial-success policy should be explicit if sources are
  isolated.
- Add parser fixtures/contract tests for each provider and mapping tests for the
  canonical model.

## HTTP and frontend boundaries

- Axum handlers authenticate, validate/parse transport input, call one
  application use case, and map its result to an HTTP response. They do not
  implement business workflows or embed SQL.
- Session/API response DTOs are not domain entities. Map at the HTTP boundary.
- The frontend calls feature API clients/services; components do not own
  endpoint construction or authentication policy.
- Browser route guards are usability only. Authorization is enforced by the
  backend.
- Session tokens remain in HttpOnly cookies and are never exposed to JavaScript
  or local storage.

## Testing and change checklist

For each feature, add the level of test appropriate to its boundary:

1. Domain unit tests for invariants and value-object behavior.
2. Application tests with fake ports for use-case orchestration and failure
   paths.
3. Adapter integration/contract tests for SQL mapping, provider parsing,
   idempotency, and transaction behavior.
4. HTTP tests for status codes, auth, DTO validation, and response mapping.
5. Frontend tests/build for API states, localization, and provenance display.

Before merging, ask:

- Are dependencies pointing inward?
- Is there a use case for each business operation?
- Are repository ports aggregate-oriented and infrastructure-independent?
- Are reads query-shaped and writes command-shaped without unnecessary CQRS
  infrastructure?
- Are transaction and retry boundaries explicit?
- Do external effects require an outbox, and do retried inputs require an
  inbox?
- Are source provenance and official links preserved end-to-end?
- Are authorization and sensitive-token rules enforced server-side?
- Are known architecture gaps recorded below rather than hidden?

## Current conformance gaps

The following are known deviations and migration targets, not approved
exceptions:

| Area | Current implementation | Target |
| --- | --- | --- |
| Tender writes | Sync coordinates a repository port; alert keyword/budget policy is tested in the application layer while notifications are still inserted atomically by Postgres | Preserve the transactional boundary; consider separate provider adapters if source operations need independent scheduling |
| Tender reads | Search results and overview use typed application read models; export workbook mapping remains in the HTTP handler | Move export formatting behind an export use case/adapter if export formats or callers expand |
| Saved searches/alerts | Handlers and Postgres use typed saved-search, filter, and notification models; unknown string filters remain forward-compatible | Keep API serialization at the HTTP boundary and add compatibility tests when filter fields evolve |
| Feed boundary | HTTP fetching and Atom/CODICE parser are in infrastructure; one adapter currently reads both feeds and maps records to canonical `Tender` | Split feeds into independently observable adapters if source-specific scheduling or health is required |
| Tender identity | Database identity is now `source_key` (`source:source_id`); migration preserves the provider's original `source_id`, and a PostgreSQL test verifies same-ID records from two sources coexist | Namespace format is coupled to stable source keys; maintain a migration path if the key format changes |
| External OCR | Application OCR use cases call `OcrModel`; image encoding and OpenAI-compatible HTTP implementation are in infrastructure, with a local HTTP contract test | Add provider-specific coverage when supporting additional OCR vendors |
| Webhook delivery | PostgreSQL persists job completion and webhook intent in one transaction; relay retries with a bounded schedule; admin API lists/replays exhausted deliveries; DB-backed relay tests cover HTTP success, failure, exhaustion, and replay; relay emits structured outcome logs | Export structured outcomes as operational metrics and alert on sustained failures |
| Error boundary | Domain and application ports use `core::errors::CoreError`; only infrastructure maps it to HTTP, while `errors::AppError` remains a compatibility alias for existing handlers/adapters | Keep new core code on `CoreError` and retire the compatibility aliases as infrastructure call sites are migrated |
| Query DTOs | Tender search, overview, saved searches, and notifications use typed read models; unrelated processing/API-client projections still use JSON values | Type remaining read ports as their contracts stabilize; keep intentionally dynamic processing rows flexible |
| Sync history | Sync use case uses `TenderSyncRepository`; the in-process periodic trigger coordinates replicas with a PostgreSQL advisory lease | Move scheduling to a dedicated worker if deployment topology needs independent scaling or schedule control |
| Provider contract tests | Atom/CODICE parsing, pagination, pagination-loop rejection, page-failure rejection, response-size/page-cap rejection, provenance mapping, source-scoped deduplication, and PostgreSQL collision persistence have tests | Add sanitized snapshots for both official feed variants before enabling another provider |
| MCP integration | Local stdio adapter uses OAuth client credentials and calls the authenticated tender HTTP API; optional sync uses the existing durable command queue with a distinct requester identity and `tenders:sync` scope | Keep MCP tools as transport adapters over existing query/command endpoints; add behavior through application use cases and API contracts |

Refactor incrementally behind existing API contracts. For each migration, add
tests before moving behavior and avoid a broad rewrite that changes tender
search, alert, or provenance semantics.
