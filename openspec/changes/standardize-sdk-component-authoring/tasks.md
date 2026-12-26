# Tasks

## 1. Freeze the baseline and migration boundaries

- [ ] 1.1 Audit the SDK exports, macros, templates, GTM tree, Studio labels, documentation and downstream fixtures against design §1. Publish the old-to-new name table with conflict resolutions, supported paths, deprecation window, explicit breaking Sandbox rename and removal version. Verify it against an external compile fixture using current imports.
- [ ] 1.2 Inventory obsolete SDK and project code, readers, saved releases, run versions, approvals, retries, notifications, source records and fixtures using the §7 and migration ledgers. Verify a scoped read-only report against seeded v1–v4 data, including unknown versions that block deletion. Record a disposition and owner per entry.
- [ ] 1.3 Capture synthetic golden tests for current IDs, permissions, contracts, source limits, review paths, graphs, role bindings and delivery receipts. Verify the baseline suite offline and record the named model profiles prerequisite, including which eligibility, evidence and release contracts must land before integration.

## 2. Standardize named declarations

- [ ] 2.1 Implement the §1 public names, typed exports and attributes alongside explicit builders. Document the prelude and test `authoring::McpServer` versus the runtime trait, `mcp_server` selection, collisions, renamed imports, invalid signatures, generic row types and parity of metadata, validation and effects across every family.
- [ ] 2.2 Extend `project!` with named descriptors and trusted built-in origins. Derive definition locations and scoped owner metadata. Prove declaration order and aliases preserve identity, and extra files, references or imports cannot enable an unselected operation, grant or listener.
- [ ] 2.3 Normalize `workflow`, `step` and `storage` selections and document the builder equivalent. Test ready and deferred workflows in either order, enabled and disabled resources, recorded dependencies, one step name, wrong type, missing owner, cycles, duplicate names and foreign handles before any side effects.
- [ ] 2.4 Implement reciprocal typed tool and step binding in the consumer. Use `authoring::Tool<I, O>` for the reusable Tool and test coexistence with the qualified runtime trait. Test both directions with narrowed contracts, effects, grants, approvals, path identity and one call. Reject recursive aliases, invalid coercions and permission escalation. Include a reusable multi-stage workflow example.

## 3. Simplify workflow and messaging behavior

- [ ] 3.1 Add SDK graph operations for typed validation, maps, branches, parallel joins, ranges, bounded lists, child calls, approvals and termination. Document control ownership and test deterministic ordering, incompatible edges, failure aggregation and budget limits.
- [ ] 3.2 Add explicitly selected Call Agent with named targets and typed requests and results. Verify absent, incompatible and unauthorized targets fail and that both GTM and HR can reuse it with separate approvals, budgets, tool rights and no implicit Reply.
- [ ] 3.3 Reject pure model effects and implement receipt-aware recovery. Exercise pre-dispatch retry, lost acknowledgement, replay after completion, cancellation, revoked authority and interrupted Reply. Assert exact provider, tool and delivery counts, conserved budgets and blocked ambiguous outcomes.
- [ ] 3.4 Consolidate messaging routing, authorization and receipts into the SDK. Publish the Reply, Notify and Notify Group differences. Test origin enforcement, private recipients, 2–16 limits, text and A2UI, partial retry and no live send in the fixtures.

## 4. Generate project startup and source evidence

- [ ] 4.1 Build the SDK starter hook and launch macro from §8. Replace string matching in the GTM build with typed ownership checks and deterministic module generation. Verify clean and incremental builds after added, moved and removed inputs, and reject ambiguous paths, symlinks and stale manifests.
- [ ] 4.2 Consolidate command handling, workspace selection, canonical root checks and Git/build evidence verification behind one launch path. Document CLI and Compose usage and exercise list, select, generate, check, inspect, offline demo and denied cross-root operations without opening live services.
- [ ] 4.3 Derive conditional settings and one storage plan from the selected project. Test supplied stores and memory, SQLite and isolated PostgreSQL, invalid settings, required durability, report provisioning denied by default, startup rollback and ownership-aware teardown.
- [ ] 4.4 Port trusted startup policy, mode-specific credentials, environment precedence, developer token handling, Slack installation and Studio socket isolation to reusable bootstrap. Test redaction, token conflict, workspace rejection, signed fixture ingress, HTTP and Socket mode validation, public admin denial and zero accidental live activation.

## 5. Host and observe the same project

- [ ] 5.1 Implement typed server policy and normalized protected route declarations. Document an authenticated custom route and test input and output validation, prefixes, origins, body limits, reserved collisions and unsafe remote binds before readiness.
- [ ] 5.2 Expose optional host mounting over the verified compiled project. Run the default and a supplied adapter through shared chat, progress stream, cancellation, custom route, admin isolation and startup rejection tests, including unsupported mandatory capabilities and partial initialization cleanup.
- [ ] 5.3 Implement ordered request hooks and bounded typed context. Verify early rejection without downstream effects, reverse exactly-once completion on errors, success, timeout, disconnect and cancellation, original signed bytes, spoofed identity rejection and concurrent subject isolation across nested calls.
- [ ] 5.4 Add typed observability and subscriber ownership to both hosts. Document opt-in settings. Test safe correlated outcomes, sampling-independent counts, duration labels, redaction, single installation, unavailable backend, bounded loss and deadline-limited shutdown with a local recording exporter.

## 6. Migrate GTM declarations and settings

- [ ] 6.1 Integrate the approved `add-named-model-profiles` contracts. Migrate to `model_profiles/` with shared defaults, per-agent selections and offline bindings. Verify effective request settings, ceilings, alternatives, approval and pinned evidence using fixture models without reimplementing the profile catalog.
- [ ] 6.2 Implement typed `leads`, `lead_qualifications`, `primary_storage`, workspace and `Sandbox` declarations. Verify `#[sandbox]`, `sandbox` selection, timeout and network settings, and a single Sandbox label in Studio without a separate policy alias. Prove independent construction, relationships, backend validation and handle scoping. Document resource ownership and verify no reporting dependency in the minimal starter.
- [ ] 6.3 Port GTM and HR memory with separate eight-message histories. Test thread and identity isolation, trimming tool pairs, opt-in recall versus write, deletion, expiry and denied use without required permissions, storage or embedding support. Document defaults and retention.
- [ ] 6.4 Replace double agent declarations and project configuration closures with one named GTM declaration and default HR. Keep channels, memory, tool, profile and processor choices with the agent. Verify Web and Slack access, prompts, guard diagnostics and authorized follow-up in adjacent tests.
- [ ] 6.5 Implement the sealed intake assessment and typed handler. Test forged chat input, stale or foreign results, revocation on resume, changed facts and missing values. Assert one qualification, verified follow-up and no repeated assessment or send on review.
- [ ] 6.6 Replace qualification indirection with one selected tool and direct intake step. Migrate `internal_draft` to an isolated-test opt-in function with adjacent tests for blank, 8192-byte, multibyte overflow and exact output. Verify the two draft workflows and the qualification trace against the baseline.
- [ ] 6.7 Replace both response adapters with SDK Call Agent and explicit Reply. Port the six non-report graph helper consumers listed in §6. Compare chat, non-chat, approval, branch, loop, error and child execution traces and step limits against golden cases.
- [ ] 6.8 Port the seventh helper consumer, the optional report. Verify disabled inspection, durable single record and assessment, bounded isolated render, expiry and interrupted recovery using synthetic fixtures. Confirm only render-report has sandbox access and ordinary calls write no report data.

## 7. Finish the example and Studio review path

- [ ] 7.1 Migrate trigger definitions, Slack and Web policies, and the opt-in notification webhook to named sources with adjacent tests. Verify schedule behavior, filters, signatures, sender and target policy. Keep generic delivery and historical graphs out of normal authoring.
- [ ] 7.2 Lower the four inline trigger pairs in §5 into existing scoped dispatch bindings with shared reverse lookup. Test each pair, multiple triggers per workflow, preserved IDs and accounts, missing, ambiguous and incompatible selections and no activation on selection.
- [ ] 7.3 Reduce GTM `project.rs` to the illustrated inventory plus pairs and `main.rs` to one launch call. Port retained demo/test consumers and remove repeated module, settings and CLI wiring. Verify with a structural fixture and document where every formerly inline choice lives.
- [ ] 7.4 Generate and reconcile the ten supporting records in §7, owner locations and historical source links. Test reproducible generation, inactive reporting, constrained pair diffs, stale checkout and concurrent edit refusal, prompt-only and read-only restrictions and prohibition of database-only publication.
- [ ] 7.5 Update Studio names including MCP Servers and MCP Server, contextual usage, protected pair navigation and owner-specific review. Test both directions, agent channel choices, historical URLs, hidden permissions and current versus deployed evidence. Verify keyboard and narrow layouts with isolated Compose and record the browser cases.
- [ ] 7.6 Publish runnable public starter, first tool, step, agent, named resource, workflow and custom host guides. Compile the documented examples from outside the repository using public dependencies alone. Run the adjacent tests, one-call launch and an authorized fixture invocation without network or private imports.

## 8. Migrate durable state and remove obsolete paths

- [ ] 8.1 Implement scoped dry-run, backup verification, version checks and repeat-safe migration for supported legacy work. Test interruption and retry with pending approvals, previous intake and answer graphs, historical source evidence and v1–v4 release identities. Document blocked records and rollback.
- [ ] 8.2 Port notification-batch, notification-delivery and prior webhook receipts. Prove one safe continuation after partial delivery, no duplicate sends and correct actor and child identity. Verify restored data against the original release with dispatch disabled.
- [ ] 8.3 Apply the consumer ledger to `steps/legacy.rs`, `steps/graph.rs`, `steps/generate_response.rs`, retired qualification, notification and application recovery code, old JSON, loaders, aliases, SDK helpers, stale index entries and unused fixtures. Delete only after verified migration or drain. Confirm no active consumers remain, and fail the release on unresolved state.
- [ ] 8.4 Publish the versioned conversion and deletion guide. Test the previous public consumer on the transition version and migrated consumer against the breaking build. Verify obsolete paths are absent at the declared boundary and historical runs retain truthful diagnostics.

## 9. Verify release readiness

- [ ] 9.1 Run `cargo fmt --all -- --check`, `cargo check --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, isolated persistence suites and `cargo run -p agent360-gtm-agents --locked` in fixture mode. Record all results and any skipped prerequisites.
- [ ] 9.2 Run Studio `bun run typecheck`, `bun test` and `bun run build`. Verify offline startup, source preview, review, rebuild, authenticated access and run evidence together on isolated Compose with no real external sends. Check each design §9 comparison gate against implementation evidence.
- [ ] 9.3 Run strict change and repository OpenSpec validation. Attach a release checklist mapping scenarios to actual tests, source manifests and upgrade evidence. Verify no unresolved authorization, compatibility, data migration or example blockers remain before release.
