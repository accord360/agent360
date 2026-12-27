# Tasks

## 1. Agent composition and GTM

- [x] 1.1 Generate typed tool descriptors with source, schema, effect and scoped context. Test single-argument compatibility, context exclusion and malformed inputs and outputs.
- [x] 1.2 Add agent-local tool and processor collections to the SDK registry. Test shared identity, conflicting declarations, legacy registrations and no implicit grants.
- [x] 1.3 Expose workflows and agents as typed tools. Verify denied delegation cycles, budget propagation and isolated child permissions.
- [x] 1.4 Attach qualification and lead processing on GTM and remove both standalone selections. Regenerate sources and verify intake, optional reporting, HR isolation and original file ownership.
- [x] 1.5 Update AUTHORING and the GTM README. Compile the direct attachment example in a standalone consumer.

## 2. Guardrails and generation

- [x] 2.1 Add ordered stage and per-call processing with mandatory guards. Verify denial before inference and argument revalidation against approval receipts.
- [x] 2.2 Supply normalization, injection screening and masking guards. Test split content, history, tool results and telemetry for leakage and document failure behavior.
- [x] 2.3 Add shared generation and typed result APIs with stop conditions. Test malformed final JSON, tool round trips, usage and budget exhaustion.
- [x] 2.4 Wire provider capability checks and explicit formatting. Test native, unsupported and tool-free formatting paths with offline protocol fixtures.
- [x] 2.5 Document and exercise typed GTM output in a runnable example. Confirm normal HR and Slack interactions retain text replies.

## 3. Human decisions

- [x] 3.1 Add agent and tool approval policies, conditional decisions and safe decline reasons. Test changed inputs, cancellation and denied effects.
- [x] 3.2 Add versioned pending calls and typed resume data to durable stores. Test restart, invalid answers, competing consumers and uncertain effects.
- [x] 3.3 Expose authorized SDK and HTTP decisions. Document and exercise GTM clarification and review with wrong-caller and duplicate-decision tests.

## 4. Streaming

- [x] 4.1 Connect provider streams to guarded text and provisional object events. Verify fragmented calls, final-only adapters and buffered guards with offline fixtures.
- [x] 4.2 Add bounded output storage with retention and scoped cursors. Test cross-worker catch-up, gaps, expiry and revoked access on shared storage.
- [x] 4.3 Implement SDK and HTTP follow, until-idle and explicit stop. Document and test a GTM disconnect, human pause, reconnect and cancellation without duplicate work.

## 5. Opt-in code mode

- [x] 5.1 Define separate code tool subsets and a broker using normal authorization and receipts. Test recursion, unauthorized calls, malformed messages and exhausted budgets.
- [x] 5.2 Add a pinned isolated TypeScript backend with workspace admission and cleanup. Verify host file, credential and network denial plus time, output and resource limits in isolation tests.
- [x] 5.3 Integrate a metered JavaScript interpreter and persisted continuations. Verify restart during approval and suspension, declined calls, incompatible snapshots and exactly one committed prior invocation.
- [x] 5.4 Document both providers and add an opt-in GTM batch qualification example. Test aggregation with both backends and absence of code tools on default GTM and HR launches.

## 6. Integration

- [x] 6.1 Run locked SDK, GTM, application, storage, provider and adapter suites plus formatting, Clippy and public API checks. Verify release recovery, demo, five named triggers and live credential preflight.
- [x] 6.2 Run strict OpenSpec validation and verify each acceptance scenario against recorded test results before marking the change complete.

## 7. Full agent reference comparison

- [x] 7.1 Pin upstream and map Agents documentation, reference entries and regression scenarios to local tests. Track unmatched contracts separately from original acceptance.
- [x] 7.2 Add ordered provider repair, bounded retry, opt-out, safe transient prompt changes and exhaustion tests across standard and durable paths.
- [x] 7.3 Test processor ordering, request state, abort persistence, caching, signals, background notifications and callback behavior.
- [x] 7.4 Implement and verify dynamic configuration, lifecycle, stop conditions, model fallback, usage, client tools, projection and agent networks.
- [x] 7.5 Verify partial objects, stream buffering, remote stop, durable fencing, parallel suspension, list and delegated recovery.
- [x] 7.6 Compare code providers, connected tools, isolation, branching, restoration and limits with upstream programs.
- [x] 7.7 Verify skills, channels, voice, scoring, integration adapters and compatibility getters. Record test evidence and gaps for every reference family before declaring parity.
