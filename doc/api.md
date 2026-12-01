# External API

The external API provides read-only access to tender records already persisted
by this application. It currently includes records synchronized from PLACSP and
aggregated platforms; it does not query licit.es or promise a complete historical
archive.

## Contents

- [Interactive API reference](#interactive-api-reference)
- [Authentication and authorization](#authentication-and-authorization)
- [Tender endpoints](#tender-endpoints)
- [Identity and provenance](#identity-and-provenance)
- [Related project documentation](#related-project-documentation)

## Interactive API reference

With `ENABLE_API_DOCS` enabled, the API serves:

- `/api/docs` — Scalar, recommended for browsing and trying requests.
- `/api/swagger` — Swagger UI.
- `/api/openapi.json` — generated OpenAPI specification.

In the development Compose environment, these are available under
`http://localhost:8085`. API documentation is disabled in production by default;
enable it only when appropriate for the deployment.

## Authentication and authorization

External consumers authenticate with OAuth client credentials. An administrator
creates and manages clients in the application. `tenders:read` grants read-only
catalog access; manual synchronization requires the separate `tenders:sync`
scope.

1. Request an access token from `POST /api/ext/auth/token` with `client_id` and
   `client_secret`.
2. Send the returned access token as `Authorization: Bearer <access_token>`.
3. Request a new token when the access token expires. The refresh endpoint is
   `POST /api/ext/auth/refresh`.

Catalog query endpoints are restricted to managed OAuth clients: browser
sessions and service API keys cannot substitute for the client scope.
Synchronization commands accept either an admin session or a managed OAuth
client with `tenders:sync`; the command enqueues background work and does not
run the import in the HTTP request.

For the wider identity model, see [Identity and access paths](architecture.md#identity-and-access-paths)
and [Security boundaries](operations.md#security-boundaries).

## Tender endpoints

| Method | Endpoint | Description |
| --- | --- | --- |
| `GET` | `/api/v1/tenders` | Search and paginate the stored tender catalog. |
| `GET` | `/api/v1/tenders/{tender_key}` | Fetch one tender by its stable key. |
| `GET` | `/api/v1/tenders/overview` | Read catalog totals and source counts. |
| `POST` | `/api/v1/tender-sync/run` | Enqueue an immediate sync (`tenders:sync`). |
| `GET` | `/api/v1/tender-sync/jobs/{id}` | Read the status of a job requested by this actor (`tenders:sync`). |

Search supports `published_on`, `published_from`, `published_to`, `max_amount`,
`q`, `include_total`, `limit`, and `offset`. Page size defaults to 50 and is
limited to 200. The response contains the matching `items`, pagination
information, and catalog provenance.

The detail endpoint accepts a `tender_key` in the form
`source:source_id`, for example `placsp:official-id`. The actual key is returned
in each search item as `tender_key`.

Consult the generated OpenAPI spec for the current response fields and parameter
definitions. The public tender response uses dedicated API DTOs so changes to
the internal domain model do not silently redefine the external contract.

## Identity and provenance

Responses retain the provider-namespaced `tender_key`, original `source_id`,
stable `source`, display `source_name`, and official `detail_url` when
available. These fields identify the upstream record and help consumers trace
data to its source. Do not treat the local catalog as a live query to the source
platforms.

The source-adapter requirements are documented in
[Tender source adapter contract](design-principles.md#tender-source-adapter-contract).

## Related project documentation

- [Backend HTTP API groups](backend.md#http-api-groups) — route families and
  implementation pointers.
- [Identity and access paths](architecture.md#identity-and-access-paths) —
  caller types and authorization model.
- [HTTP and frontend boundaries](design-principles.md#http-and-frontend-boundaries) —
  DTO and layering rules.
- [Configuration checklist](operations.md#configuration-checklist) — production
  setup, including `ENABLE_API_DOCS`.
- [Security boundaries](operations.md#security-boundaries) — rate limits,
  authentication boundaries, and deployment considerations.
- [Observability and maintenance](operations.md#observability-and-maintenance) —
  health checks and operational commands.
