# Workspace and Sandbox verification

The thirty scenarios below map to tests in [mounted.rs](../../../../packages/sdk/tests/mounted.rs), the [external consumer](../../../../scripts/fixtures/workspace-project.rs) and the indicated integration suites. Tests use synthetic data. No live deployment, desktop control, hosted embedding requests or messaging are required.

| Capability | Scenario | Evidence |
| --- | --- | --- |
| workspace-services | Search modes and availability | search_is_scoped_and_fresh — keyword, vector and hybrid, incompatible or denied embedding binding |
| workspace-services | Restore index freshness | search_is_scoped_and_fresh — refresh, edit, deletion, purge and dimension change |
| workspace-services | Reuse a query in another scope | search_is_scoped_and_fresh — sibling lease and foreign query |
| workspace-services | Inspect a symbol | language::read_only_language_session — isolated protocol fixture over bounded duplex transport, four methods and UTF-16 offsets |
| workspace-services | Mismatch or unsupported operation | language::read_only_language_session — binary change, out-of-root URI, server edits, stale bytes, unavailable isolation and shutdown |
| workspace-services | Unsupported desktop | computer::desktop_sessions — local and unsupported capability denial |
| workspace-services | Control one approved desktop | computer::desktop_sessions — private frame budget, foreign owner, expiry and one-use interaction consent |
| agent-workspaces | Share one definition | explicit_declarations_and_scope, competing_changes_and_consumer_narrowing, agent_command_references_require_explicit_selection and the external consumer |
| agent-workspaces | Use a filesystem on its own | mounted_tools_run_in_authorized_workflow and bounded_memory_listing_and_quota |
| agent-workspaces | Three independent mounts | local_snapshot_and_external_mount, synthetic_roots_and_unused_mounts and the external consumer |
| agent-workspaces | Deny ambiguous and escaping paths | routing_review_and_replay and local_snapshot_and_external_mount — aliases, traversal, links, socket and directory replacement |
| agent-workspaces | Review and replay a mutation | routing_review_and_replay and competing_changes_and_consumer_narrowing — receipt, denial and stale base |
| agent-workspaces | Concurrent users and restart | scopes_and_partial_acquisition and external consumer — tenant, caller, nested use, thread leases and reauthorization |
| agent-workspaces | Clean up a failed open | scopes_and_partial_acquisition — close counter after partial failure |
| sandbox-execution | Use the built-in LocalSandbox | explicit_local_launch and the external consumer — disabled and shared worker checks, template pin, environment and private staged copy |
| sandbox-execution | Refuse an inadequate provider | capability_recheck_and_staged_review and explicit_local_launch — refusal before dispatch |
| sandbox-execution | Extend without special treatment | capability_recheck_and_staged_review — independent provider loses isolation |
| sandbox-execution | Verify a shared view | shared_proof_and_visible_bytes — bound read-only lease, scoped proof and checked bytes |
| sandbox-execution | Bridge selected inputs and outputs | capability_recheck_and_staged_review — hidden source excluded, bounded export, rejected review and stale consent |
| sandbox-execution | Stop only one job | local_cancel_revoke_reconcile_and_sibling, quarantine_replaced_scratch_and_stop_descendants and adapters/tests/isolation.rs — timeout, noisy output, cancellation, child cleanup and quarantine |
| sandbox-execution | Lose the completion acknowledgment | capability_recheck_and_staged_review and local_cancel_revoke_reconcile_and_sibling — reopen receipt directory, replay completed response and refuse unknown intent |
| sandbox-execution | Render one qualification | GTM durable_report_resumes_after_persistence_and_lost_ack, release_report_recovers_only_with_the_original_contract, report_retry_reuses_the_scoped_assessment_and_artifact and reporting_is_explicit_and_inspection_only_returns_contracts |
| skill-resources | Load one skill | reviewed_skill_with_assets and external consumer — bounded metadata and approved resource activation |
| skill-resources | Disambiguate before activation | reviewed_skill_with_assets — duplicate short name versus explicitly selected directory |
| skill-resources | Reject untrusted changes | reviewed_skill_with_assets — modified resource, revoked grant, traversal and unrecognized metadata |
| studio-configuration | Compare tools with command visibility | Studio project-browser.test.tsx and the external project's source index — three mounts, one input, local trust label, denied and unavailable details |
| studio-configuration | Review the owner | GTM review_compiled_sources_in_studio, inspect-sources, git_report_index_only_contains_contracts and Studio checkout.mts — protected owner, reviewed settings identity, stale and unauthorized proposals |
| studio-configuration | Navigate with limited space | Disposable Studio browser walkthrough below and project-browser.test.tsx — keyboard, narrow layout, empty and restricted states |
| studio-configuration | Inspect a denied or timed-out command | scoped_private_evidence, local_cancel_revoke_reconcile_and_sibling, adapters project_only_safe_fields_from_matching_trace and shared_store_isolates_identical_dispatches_and_trace_queries_by_workspace |
| studio-configuration | Refuse stale consent | capability_recheck_and_staged_review, computer::desktop_sessions and Studio playground-browser.mjs — changed pins, one-use consent and isolated comparison |

## Rehearsal

1. On Unix, run `cargo test --locked -p agent360-sdk --test mounted` with Python 3 and standard Unix utilities available. Run `python3 scripts/check-workspace-consumer.py` with cached Rust dependencies. The latter creates a temporary external crate and two scoped users. The host resolves the reviewed step's access from the built project, runs a pinned copy against staged input and separately accepts the candidate. The reviewer reads documentation, the step owns the change, and the other user cannot read or apply it.
2. Use `cargo run --locked -p agent360-gtm-agents -- inspect-sources` and `check-sources`. The default workflow is inactive. The selected definitions remain reviewable and protected. Test the enabled consumer with `cargo test --locked -p agent360-gtm-agents --bin gtm-agents lead_qualification_report`. Provide local image IDs in AGENT360_TEST_IMAGE and AGENT360_TEST_RENDER_IMAGE for the ignored adapter isolation tests and the ignored GTM durable report test. These checks used locally cached Debian bookworm-slim and Python 3.13-slim Linux images.
3. Use a disposable PostgreSQL 17 service and separate empty databases for opt-in storage, catalog, trigger, service, profile, Studio and recovery tests. Use Node with TypeScript support for the compiled writer integration and `node --test tests/checkout.mts` under Studio. Run Studio's Bun tests with the CLI and source fixture built, followed by typecheck and build.
4. In a disposable Docker Compose project, use fixture models, Slack off, a private harness with SQLite and a loopback Studio. Sign in locally and open the report-builder Sandbox. Tab to Workspace access, press Enter, inspect read-only access, staged input.json and report.json output, then Escape and check focus. Verified at 1340 and 380 pixels without dialog overflow. GTM Settings showed no workspace. Ran the Playground draft comparison, retry, restore and isolated tool walkthrough. The separate three-mount and LocalSandbox render checks use synthetic Studio data.
5. Run format verification, locked workspace check, strict Clippy, locked workspace tests, and `openspec validate --all --strict`. Normal hooks remain enabled.

## Limits and rollout

Only use the local process adapter for trusted, reviewed, non-detaching commands on an operator-controlled Unix machine. It cannot provide OS isolation. Use immutable, dedicated snapshots and private journal storage. An unknown intent, cleanup failure, unverified provider or missing original release blocks automatic recovery. Preserve scoped receipts and prior releases during rollback.

A simulated desktop, deterministic local embeddings and a framed test language process exercise the optional contracts. A real desktop backend, external embedding provider, installed language server and non-Unix runner were not exercised. Providers must independently enforce isolation, cancellation, protocol deadlines and expiry. Keep unsupported services disabled. Historical manifests without mount evidence stay readable with unavailable details.

## Additional checks

Studio passed 84 Bun tests, 17 checkout tests, typechecking and the production build. The SDK Git review fixture `report_schema_and_sandbox_checks_are_source_only` checks the builder source and versioned descriptors together, including an unapproved provider switch. Sixteen isolated PostgreSQL test invocations covered the persistence paths, including recovery and cutover. Separate runs covered Docker isolation, the pinned report renderer, the Studio writer and the standalone SDK project. The independent `publication_worker` fixture requires committed release checkouts and was outside this rehearsal.
