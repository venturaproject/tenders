# Security review and maintenance criteria

This is the living security checklist for Tenders. It records trust boundaries,
controls to preserve, and gaps to revisit as the application changes. It is not
a security certification or penetration-test report.

Tenders processes public procurement notices, user/account data, API credentials,
uploaded spreadsheets and documents, and (when enabled) content sent to an
external AI provider. Protect account access, integration credentials, stored
files, database integrity, and service availability.

## Scope and trust boundaries

```text
Browser / external API client
       │ same-origin session cookie / OAuth bearer token / service API key
       ▼
Nginx edge ─────► static frontend
       │
       └────────► Axum API ─────► PostgreSQL
                    │             └─ users, sessions, API clients, tenders,
                    │                jobs, and webhook outbox
                    ├───────────► Redis (shared rate-limit state)
                    ├───────────► batch upload volume
                    └───────────► configured webhook / OCR model provider
```

In the production Compose topology, Nginx is the only published service;
Postgres, Redis, and the API are internal. Use HTTPS at Nginx or at a trusted
upstream TLS terminator. The development stack and example credentials are not
production configuration. See [operations](operations.md) for deployment
requirements.

## Threat review

| Threat | Example | Existing controls | Review / follow-up |
| --- | --- | --- | --- |
| **Spoofing** | Guess an admin password or steal a session/API credential | Argon2 password hashes; generic login failures with a dummy hash for unknown users; opaque expiring sessions; API-key comparisons are constant-time; authentication rate limits; password length is bounded to 128 bytes | Verify limits and trusted client-IP handling at the real ingress; consider MFA for administrators |
| **Tampering** | Change a protected setting, abuse a scope, or submit malicious files | Server-side session, role, and OAuth-scope checks; request/body, upload, archive-expansion, and spreadsheet-cell limits; canonicalized batch paths | Add authorization-negative and parser-boundary tests for each new route and file format |
| **Repudiation** | Deny a manual sync or webhook retry | Structured request tracing and persisted job/outbox state | Define audit-event coverage, retention, access, and alerting; avoid logging credentials and sensitive payloads |
| **Information disclosure** | Leak credentials, uploaded documents, or data sent to an AI provider | API credentials are not meant to be exposed to the browser; production internal network; cookie flags; configurable CORS; explicit warning and opt-in config for OCR | Protect database, uploads, backups, logs, and provider credentials; document data handling and retention for third parties |
| **Denial of service** | Flood login/API, upload a zip bomb, or trigger costly OCR | Nginx and Axum rate limits; connection/body limits; file-size, uncompressed-size, and cell-count ceilings; OCR token/input/time ceilings | Rate limits are per IP and can fail open on Redis errors; test actual proxy topology, concurrency, and expensive operations |
| **Elevation of privilege** | Use an admin route or external API beyond granted access | Server-side role and scope enforcement; API-client authorization and quotas; disabled users lose access through authentication checks | Keep tests for missing roles/scopes, revoked clients, inactive users, and guessed object identifiers |

## OWASP-oriented checklist

Revisit relevant items whenever authentication, routes, persistence, uploads,
integrations, or deployment configuration changes.

### Access control

- Enforce authentication and authorization on the server, not through UI
  visibility.
- Keep admin role checks and per-operation OAuth scopes at the API boundary.
- Confirm resource ownership/authorization for every identifier accepted from a
  caller; add negative tests for unauthorized and unknown IDs.
- Session cookies use `SameSite=Lax`; the current CSRF endpoint is a no-content
  compatibility endpoint, not a token mechanism. Reassess the CSRF/Origin policy
  if cross-site browser use or cookie-authenticated mutations change.

### Authentication and credentials

- Passwords are hashed with Argon2id. Login failures do not distinguish an
  unknown account from an incorrect password.
- Session cookies are `HttpOnly`, `SameSite=Lax`, path `/`, and seven-day
  lifetime; `Secure` is configured with `SESSION_COOKIE_SECURE`.
- Sessions and OAuth/API credentials should be treated as secrets: do not put
  them in URLs, logs, analytics, or error messages.
- Add and test a maximum password length at login, user creation, password
  changes, and seed-user setup. The current bound is 128 UTF-8 bytes (minimum
  8 bytes for managed accounts; 12 bytes for production seed password).
- Production must use strong, unique secrets and HTTPS; do not rely on example
  defaults. Consider MFA for privileged accounts.

### Input, files, and injection

- The Rust API is the security boundary. Validate types, lengths, ranges,
  enums, and business invariants server-side before expensive work or storage.
- Keep SQL parameterized and dynamic SQL fragments restricted to static
  allowlists.
- Treat uploads and archive members as untrusted. Keep `MAX_FILE_SIZE_MB`,
  `MAX_UNCOMPRESSED_MB`, `MAX_CELLS`, Axum body limits, and Nginx's
  `client_max_body_size` aligned with available resources.
- Preserve path canonicalization and containment checks for batch files.
- Add malformed and boundary fixtures when parser or document-processing code
  changes. Never trust client-provided MIME types as proof of file format.
- OCR/PDF extraction may transmit submitted content to the configured external
  model provider. Enable only with an approved provider and data policy; the
  upstream API key must remain server-side.

### Rate limits and proxy trust

- Nginx applies per-IP API and stricter authentication limits; Axum also
  enforces configurable per-IP limits. Redis shares Axum limiter state across
  replicas when configured; without Redis it is process-local.
- The Axum limiter fails open if Redis errors. Treat this as an availability
  choice, not a guarantee of abuse prevention.
- Keep `TRUST_PROXY` disabled unless a trusted proxy overwrites forwarded-IP
  headers. The bundled Nginx sets `X-Real-IP` from its socket peer. Configure
  trusted load-balancer ranges before relying on forwarded client addresses.
- Do not expose the API directly around the edge limits. Test throttling through
  the actual public ingress.

### Browser and transport hardening

- Axum adds `nosniff`, frame denial, a no-referrer policy, same-origin opener
  policy, and cross-domain-policy denial. It adds HSTS when secure cookies are
  enabled. Nginx also configures these headers for its HTTPS server.
- A Content Security Policy is not currently configured. Review API and static
  asset responses through the production ingress; note that Nginx `add_header`
  inheritance can be affected by locations that define their own headers.
- Set `CORS_ALLOWED_ORIGINS` to explicit browser origins for deployment; the
  default wildcard is intended for development and does not permit credentialed
  cross-origin requests.
- Use HTTPS for all non-local traffic and protect TLS private keys.

### Integrations and SSRF

- Webhook delivery must use HTTPS in production, reject private/loopback
  destinations, pin validated DNS results for delivery, and not follow
  redirects. Preserve these checks when changing delivery code.
- OCR provider URLs are operator configuration, not caller-provided URLs.
- The optional MCP adapter is a separate stdio process, not an HTTP listener. It
  calls the existing OAuth-protected API with a configured client credential;
  keep that credential in the MCP host's secret store and grant only
  `tenders:read` unless sync is deliberately enabled. Sync tools are disabled by
  default and still require `TENDERS_MCP_ENABLE_SYNC=true` plus the API client's
  `tenders:sync` scope. Treat MCP host/user input as untrusted: validate tool
  arguments, cap query/page sizes, and never expose raw secrets in tool errors.
  `TENDERS_API_URL` must be HTTPS except for localhost development.
- MCP stdio must remain attached to its intended local host. Do not wrap it in a
  publicly reachable transport without adding transport authentication,
  authorization, rate limits, and a separate threat review.
- For any future server-side URL fetching, validate every redirect and DNS
  result, block private/link-local/metadata addresses, and bound time and size.

### Logging, dependencies, and operations

- Never log passwords, cookies, bearer tokens, API keys, webhook secrets, or
  uploaded content unnecessarily.
- Define production log/audit retention, access control, and alerting. Protect
  backups and uploaded files as sensitive operational data.
- Keep lockfiles committed. Run dependency advisory audits and review base-image
  updates before releases; add these checks to CI where practical.
- Keep OpenAPI docs disabled in production unless intentionally exposed.
- Never commit `.env`, credentials, generated user data, or private TLS keys.

## Review cadence and release checks

Review this checklist when changing authentication, authorization, routes,
database access, file handling, external integrations, proxy topology, or CI.
Record review date, flows/files examined, checks run, findings, and verification.

Useful repository checks include:

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- Rust tests and `make ci`
- Rust and frontend dependency advisory audits
- Authorization, session expiry/revocation, malformed-input, file-limit, and
  rate-limit tests
- Inspect security headers, cookie attributes, CORS, and TLS through the
  production ingress
- Verify protected database/uploads backups and periodically test a restore

## Initial review notes (2026-12-02)

This was a source/configuration review, not a penetration test. Confirmed
controls include server-side role/scope checks, Argon2 password hashing,
opaque sessions, constant-time service-key comparison, request and file
resource limits, proxy-aware rate limiting, production-only HTTPS/HSTS
configuration, and webhook destination checks.

| Priority | Finding | Follow-up |
| --- | --- | --- |
| Medium | `SESSION_COOKIE_SECURE` defaults to false and config defaults include development credentials and wildcard CORS. Production validation rejects selected weak defaults, but does not replace deployment review. | Check `.env` and `APP_ENV=production`; set unique credentials, explicit CORS origins, secure cookies, and HTTPS before exposure. |
| Medium / conditional | Rate limiting is IP-based. Redis errors fail open and local limiter state is not shared across replicas. | Verify real-IP handling and edge limits in the deployed topology; configure Redis for multi-replica shared limits. |
| Low / hardening | No CSP was found in the reviewed response/edge configuration; cookie mutations rely on `SameSite=Lax` rather than a CSRF-token or uniform Origin-check middleware. | Assess an appropriate CSP and explicit Origin/CSRF policy as browser deployment requirements evolve. |
| Operational | OCR/PDF extraction can send user-submitted content to an external model provider. | Confirm provider approval, retention, and data-processing policy before enabling the API key. |
| High / deployment | The production Compose file currently lives at `doc/compose.prod.yml`, while Makefile production targets refer to `compose.prod.yml` at the repository root. The Compose file also ships default Postgres credentials and a self-signed certificate. | Do not expose this template as-is. Reconcile the Compose path; require unique Postgres credentials and mount real TLS certificates before deployment. Add production configuration checks for these requirements. |
| MCP | MCP is local stdio and routes through the OAuth API; read tools require `tenders:read`, sync is opt-in and needs `tenders:sync`. | Protect credentials in the MCP host, keep stdio private, test hostile tool arguments, and reassess before enabling a network transport. |
| Review item | CI/audit configuration should be rechecked for dependency advisories and supply-chain controls. | Run `make ci` and dependency audits; ensure release automation and image updates are reviewed. |
