# Proposal

## Why

An interactive request and a scheduled digest can share a workflow while requiring different accounts. The effective subject must stay unambiguous even when a worker retries, delegates or resumes a run.

## What Changes

- Choose User or System for each trigger binding and freeze that choice and subject at admission.
- In System mode explicitly select a designated identity and a root saved system connection for each required Connected App and authenticated MCP server. Each placement can inherit its parent's effective choice, use the root choice or select another authorized connection for the same system subject independently per dependency.
- Default User runs to the initiating user's personal connections. Permit an authorized developer to designate one approved shared service connection for a specific operation and resource scope. Enforce the user's own permissions throughout. Forbid implicit inheritance, credential fallback and switching users.
- Persist user_connection_configs, user_connections, system_connection_configs and system_connections separately. Link each setup to one registered app or MCP server, isolate tenants and preserve grant validity across edits.
- Pin the subject and each path's credential provenance through nested operations, retries, approvals and resume. Recheck live authority at use and audit decisions without secrets.
- **BREAKING** Existing ambiguous routes require explicit configuration before new admissions. Preserve provable caller-bound behavior through a documented migration.

## Capabilities

### New Capabilities

### Modified Capabilities

- `event-dispatch` — Require an immutable effective identity and explicit connection policy for each triggered execution. Separate scoped connection setup, actual authorization and execution authority.

## Impact

Depends on `declare-skill-and-mcp-access` and `compose-callable-bindings`. Extends trigger authoring, admission, run persistence and trusted credential adapters. The companion user connection change supplies interactive recovery. Additive migrations target SQLite and PostgreSQL. Authentication methods remain adapter choices.
