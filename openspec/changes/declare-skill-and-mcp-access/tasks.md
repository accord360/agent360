# Tasks

## 1. Declarations

- [ ] 1.1 Add SDK service declarations, skill resources, operation allowlists and version pins for agents and workflows. Test direct and indirect use, absent grants, forged hints and operation drift.
- [ ] 1.2 Compile deterministic manifests on top of definition references. Exercise shared paths, cycles, incompatible audiences, conditional built-ins, oversized graphs and unbounded targets.
- [ ] 1.3 Register an open-ended app fixture and a server with separate authentication, server-level Drive and tool-level Calendar and Sheets. Assert four requirements, separate path choices and zero inherited server authority.
- [ ] 1.4 Migrate connected_apps, mcp_servers and mcp_server_app_requirements in SQLite and PostgreSQL. Verify scoped keys, Git projection, two servers sharing an app, tool narrowing, atomic failures, isolated tenants, historical revisions and repeatable upgrades.

## 2. Inspection and enforcement

- [ ] 2.1 Expose permission-filtered need and reason queries and review diffs to SDK, CLI and Studio. Snapshot the Calendar example at the trigger and verify scoped redaction.
- [ ] 2.2 Enforce edge-local authority and digest checks before dispatch. Test a read path alongside a write path and an MCP simulator with mismatched audience and no network access. Test a shared server login, a separately shared company index and a missing personal Calendar grant, including a server unable to enforce user restrictions.
- [ ] 2.3 Document upgrade steps and a worked agent → skill → MCP example with separate required and effective permissions. Round-trip Company Search and the SDK Scheduling example through the same scoped registry and validate missing reference, unsupported operation and permission failures.
