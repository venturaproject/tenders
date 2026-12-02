# Tenders — technical documentation

Tenders is a SaaS workspace for discovering Spanish public-sector technology
tenders. This directory contains implementation and architecture guidance that
complements the setup guide in the repository [README](../README.md).

## Documents

- [GitHub Pages landing source](index.html) — standalone static site.
- [External API](api.md) — OAuth access, tender endpoints, interactive API docs,
  and links to related architecture and security sections.
- [MCP server](mcp.md) — local stdio server configuration for read-only access
  from MCP-compatible agents.
- [System architecture](architecture.md) — components, boundaries, request flow,
  and persistence choices.
- [Design principles](design-principles.md) — DDD/Clean Architecture rules,
  dependency direction, feature boundaries, and the current conformance checklist.
- [Backend](backend.md) — Rust layers, processing pipeline, APIs, and storage.
- [Frontend](frontend.md) — React application structure and API integration.
- [Operations and security](operations.md) — Docker topology, configuration,
  deployment, and operational security boundaries.
- [Security review](security.md) — trust boundaries, controls, threat review,
  and security maintenance checklist.

## Source of truth

These notes describe the current implementation. When behavior or configuration
changes, update the relevant document and code together. Environment variable
defaults are defined in `backend/src/config.rs` and `.env.example`; routes are
defined in `backend/src/infrastructure/http/router.rs`.
