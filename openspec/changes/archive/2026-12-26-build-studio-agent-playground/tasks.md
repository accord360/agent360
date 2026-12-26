# Tasks

## 1. Simplify everyday Studio navigation

- [x] 1.1 Rework Studio shell and Dashboard around the four primary tasks. Render a GTM catalog fixture and assert no primary Components link, technical chips, Continuation 1, Memory policies 2, Model definitions, raw keys, paths or Git panels in everyday views.
- [x] 1.2 Group Steps, Triggers and Triggered Workflows within Workflows. Extend `steps.test.ts`, `triggerPlans.test.ts` and `triggeredWorkflows.test.ts` for separate definitions, draft plans, multiple bindings and graph navigation.
- [x] 1.3 Move the full project browser to Project → Advanced and link owner settings in context. Extend `project-browser.test.tsx` and `sources.test.tsx` to check authorized kinds, locations, review context and missing access.
- [x] 1.4 Preserve typed file routes, legacy URLs and scoped query selections. Test reload, Back, Forward, restricted targets and graph links. Update the route guide in `docs/STUDIO.md` and follow its links against a test catalog.

## 2. Establish scoped test sessions

- [x] 2.1 Define harness test capabilities, grants, request and response schemas, errors and limits. Document the API and test serialization, old-host detection and rejection of hidden agents or unauthorized callers.
- [x] 2.2 Add bounded thread, branch, snapshot and event persistence in harness storage. Test additive upgrades, paging, process restart, expiry, deletion and isolation across principals, projects and environments on supported persistent stores.
- [x] 2.3 Implement authenticated thread and turn admission with scoped idempotency, revision checks and cancellation rights. Exercise races, conflicting event reuse and unauthorized direct requests in adapter tests.
- [x] 2.4 Document retention, storage prerequisites and capability enablement. Verify documented defaults against a clean install and an upgraded store without importing live transcripts.

## 3. Execute a safe experiment

- [x] 3.1 Resolve pinned configuration and allowlisted overlays using application validation. Capture the test model input to verify instructions and approved settings, reject stale bases, foreign drafts, code, internal agents and invalid contracts before inference.
- [x] 3.2 Compose a test-only executor with offline inference, private memory, schema-checked mock tools, inert rich actions and budgets. Use failing spies on every live dependency to prove nested calls, unsupported hooks, retries and delivery cannot escape.
- [x] 3.3 Fork equal comparison inputs and track separate branch runs, limits, effective settings and outcomes. Test state separation, explicit continuation from one result, one-sided timeout and baseline change.
- [x] 3.4 Add a synthetic GTM qualification thread with a repeated seat-count question and an instruction-sensitive response fixture. Assert which facts reached each side, exact mocked call counts, unchanged Git and release state, and zero real tools, live memory operations or Slack traffic.
- [x] 3.5 Enforce scoped one-use consent separately for external inference and published live dispatch including message actions. Test changed inputs, revoked grants, missing proof, replay and tool approval with fake transports. Document the legacy client migration and verify its error responses.

## 4. Deliver progress and reply evidence

- [x] 4.1 Emit committed lifecycle events and optional safe text deltas. Test incremental fixture delivery before completion, buffered providers, withheld invalid outputs, deadline, cooperative stop and interrupted attempts.
- [x] 4.2 Add authorized snapshot and streaming reads through the server-only gateway with bounded buffering. Test cursor gaps, duplicated frames, disconnect, reconnect and midstream revocation without new execution.
- [x] 4.3 Correlate branch runs with version, timing, fallback, permitted tool and memory evidence, request context and traces. Verify owner restrictions, redaction, expired telemetry and unavailable usage in run and gateway tests. Document retained versus transient evidence.

## 5. Build the agent Playground

- [x] 5.1 Add agent row entry, tab, typed URL state and private history controls. Test Settings default, legacy Chat warning, empty, loading and denied states, new thread, delete, reload and session switch with late events.
- [x] 5.2 Build the conversation, composer and progress controls using shared UI exports. Test keyboard and IME input, scroll anchoring, stop, pending cancellation, safe retry and reconnect with no duplicate answer.
- [x] 5.3 Add the selected-reply inspector and return links to Runs & traces. Extend `runs.test.tsx` and Playground tests for changing reply selection, partial evidence, fallback on success and absence of Playground on the run screen.
- [x] 5.4 Add instructions and model controls, diff, Published/Draft/Compare results and explicit handoff to existing editors. Test stale draft preservation, linked Git review, unlinked permissions, independent errors and zero implicit writes.
- [x] 5.5 Display simulation boundaries, provider cost and live confirmation as separate flows. Verify that changing mode, inputs or scope clears consent, and that keyboard shortcuts and rich replies cannot trigger unconfirmed effects.
- [x] 5.6 Polish desktop, sheet and narrow layouts in both themes. Add keyboard, focus return, live-region, wrapping, zoom and reduced-motion checks. Update `docs/STUDIO.md` with the safe GTM walkthrough and verify it using fixtures.

## 6. Verify the complete experience

- [x] 6.1 Run the GTM browser journey from Agents through diagnosis, comparison, trace return and reload on an isolated stack. Record evidence of zero live effects, test host capability rollback and verify all ordinary and advanced bookmarks still resolve.
- [x] 6.2 Perform the six-task side-by-side browser walkthrough in the design. Record ratings, versions, viewports, themes, screenshots, friction, unassessed tasks and follow-ups. Verify every Agent360 task scores at least 2 and no safety failure or clipped primary action remains.
- [x] 6.3 Run the repository pre-commit checks, Studio Bun typecheck, tests and production build, and strict OpenSpec validation. Record results, skipped coverage and any remaining comparison limitations before declaring completion.
