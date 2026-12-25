# Tasks

## 1. Resolve a workspace and its stores

- [ ] 1.1 Define workspace discovery and shared CLI and Studio project selection. Test project listing, explicit selection, unauthorized and ambiguous roots, switched projects, stale mappings and standalone compatibility.
- [ ] 1.2 Add registered storage specifications, adapter requirements and per-role bindings to the SDK manifest. Migrate GTM declarations without moving existing data. Verify shared and separate role configurations and redaction.

## 2. Select and isolate the project

- [ ] 2.1 Add the authorized Studio project picker, CLI project selection and storage review UI. Verify a Coding Agents policy edit produces a project-only diff and cannot reuse a GTM confirmation.
- [ ] 2.2 Resolve and validate environment storage bindings on activation. Test project isolation on shared databases and artifact stores, missing capabilities, migration safety, retention and rollback with pending runs.
- [ ] 2.3 Exercise a disposable GTM Agents and Coding Agents monorepo through CLI and Studio. Use synthetic patch artifacts, test results and Slack receipts. Reuse IDs across projects, switch environments, restart and demonstrate that each project retains only its own state, releases and reviewed files.
