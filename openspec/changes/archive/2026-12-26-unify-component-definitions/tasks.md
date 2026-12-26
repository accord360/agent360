# Tasks

## 1. Author and validate

- [x] 1.1 Add typed function handles and definition, usage and occurrence identifiers to core and SDK. Extend the SDK-only function authoring tests and document a direct Rust call and a registered call in docs/AUTHORING.md.
- [x] 1.2 Add project registration for all seven definition families including extensible Connected Apps distinct from MCP servers with explicit source maps. Test forward references, duplicate names, same operation on different MCP servers, atomic failure and isolation across two projects.
- [x] 1.3 Expose typed custom app and MCP server builders and adapter contracts, plus declarative references to installed adapters. Compile an unbundled Company Knowledge and Company Search project against public SDK exports. Verify discovery for owned and external endpoints and reject duplicates, missing adapters, unknown operations and unsupported scopes.

## 2. Publish discovery

- [x] 2.1 Extend versioned descriptors, edges and retained release lookups. Test three placements, two invocations and a retried effect against SQLite and PostgreSQL snapshots. Test independent subject, credential ownership and authentication metadata with redacted personal and shared records.
- [x] 2.2 Expose paginated forward and reverse discovery through the application, CLI and admin routes. Compare JSON fixtures for full, restricted and foreign scopes including hidden counts, stale cursors and read without execution.
- [x] 2.3 Document the compatibility mapping in docs/APPLICATION.md and compare starter and GTM registrations with current registry tests, including empty and legacy projects.
- [x] 2.4 Expose four named project and application collections with typed lookup and contextual discovery. Test live handles, foreign revisions, wrong kinds, server-qualified use and zero effects at lookup. Test one trigger preset reused on two routes, scoped where-used links, and absence of instance configuration and registrations without active routes.
