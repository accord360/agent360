## 1. Current release
- [x] 1.1 Remove retired registrations, tests and guidance. Refresh the Studio index.
- [ ] 1.2 Verify v5 restart with isolated fresh fixtures. Check existing checkpoints, then rebuild and restart affected services using the same database, volumes, credentials and workspace-scoped human Slack binding. Verify identity and service health before and after.

## Verification record (2026-12-27)

Seven isolated tests passed, including v5 approval recovery without repeating the assessment, delivery retry and SQLite checkpoint and synthetic Slack receipt preservation. Task 1.2 remains open. The original `agent360-rust_postgres-data` volume was unavailable. The legacy volume belongs to a separate Compose project. The source connector also rejected the checkout identity.

Rollout stopped before database or harness replacement. The original cluster identity, outstanding checkpoints, workspace-scoped human Slack binding and service health before and after a v5 rollout remain unverified. Locate the original installation and verify its identity and recovery prerequisites before resuming.
