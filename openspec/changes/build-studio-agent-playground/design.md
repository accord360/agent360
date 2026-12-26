# Design

## Context

See [the proposal](proposal.md) for the user problem. The current implementation has three separate behaviors.

| Evidence in this checkout | Consequence |
| --- | --- |
| `apps/studio-web/src/components/Studio.tsx`, `Dashboard.tsx`, `CatalogPage.tsx` and `project/{ProjectBrowser,SourceInventory}.tsx` | The shell advertises collections and a technical inventory. Catalog detail owns the Chat tab. The existing `_studio.*` file routes can remain addressable independently of the menu. |
| `components/agents/AgentChat.tsx`, `src/api/gateway.server.ts` and `packages/adapters/src/incoming/api/http/admin.rs` | A browser UUID and React state hold the visible thread. The gateway awaits a whole response, including for cursor reads. POST `/v1/admin/playground` dispatches a user message on the web surface and returns run ID, content and status. Structured messages can invoke real actions. |
| `packages/application/src/catalog.rs` and `docs/STUDIO.md` | `preview_edit` validates changes and can echo a fixed prompt fixture. This cannot establish how an edited instruction affects a follow-up. |

The accepted `studio-configuration` language puts Steps at top level and Triggered Workflows under Components. The [navigation delta](specs/studio-configuration/spec.md) deliberately changes those placements and reconciles the five-group browser with `sdk-component-sources`. Retain the separate collections, Settings default, editor contracts, schedules, registered route semantics and browser-local drafts. Preserve `local-source-edits` context throughout actual source selection, editing and review.

## Goals / Non-Goals

**Goal.** A tester can open GTM, reproduce a follow-up with synthetic data, inspect the selected turn, try a permitted change and decide whether to send it for review. The same client works offline, self-hosted and managed. The server owns execution and persistence.

**Boundaries.** First support registered, chat-exposed agents with a host-approved isolated execution plan. Test a private overlay of instructions and approved model choices or sampling fields. Show other fields read-only with a link to the proper editor. Existing published chat stays available to authorized operators. No arbitrary Rust preview, automatic modification of lead policy, provider-wide token streaming rewrite or production transcript import.

## Decisions

### 1. Organize around the user's next action

Keep Dashboard as home with operational metrics and recent work. Use one primary group for Agents, Workflows, Tools and Runs & traces. Put connection, project selection and Advanced in the project menu. Advanced opens the existing scoped `/components` browser, including definitions, relationships, source, settings, bindings and review history. This avoids losing authorized discovery by deleting that route. Everyday screens use friendly names and concise purpose text. Hide registration keys and counts for technical kinds even when the catalog grows.

Workflows opens Definitions with sibling Steps, Triggers and Triggered Workflows views. Preserve `/steps`, `/triggers` and `/triggered-workflows` and their query state. A binding selects its existing graph. Treat “stream workflows” as unresolved terminology, with no extra collection. Keep model, memory, surface and tool controls with their owning agent. A source or review action intentionally opens the technical context with repository, project path, branch, target, base and deployed identity visible before any write.

Use typed TanStack search on `/agents` for the existing agent selection plus Playground, opaque thread and turn identifiers and comparison side. Preserve old chat bookmarks as an explicit published-chat entry with warning and no auto-send. Keep legacy hashes, graph links, project filters, Back and Forward. No message text, instructions, bearer, credentials or permissions in URLs. Open a permitted run via the existing run route with an authorized return selection. Keep Dashboard metrics and Runs & traces independent of the playground.

### 2. Make the conversation the visual anchor

Provide a labeled Playground action on agent rows and a tab on eligible details. Keep ordinary row selection opening Settings. Example at desktop width, inside the shared shell:

```text
Agents / GTM                  GTM Agents · Development       Isolated test
[Published | Draft | Compare]      Offline fixture · Mock tools      Details
────────────────────────────────────────────────────────────────────────────
New thread     │ User message                         │ Instructions · Model
Recent         │ Reply                                │ Effective settings
  Today        │ 2.1 s · 1 mocked tool · Inspect      │ Draft changes
  Earlier      │ Selected reply · Fallback            │ Selected reply
               │                                      │ Trace · Tools
               │ [ Message GTM…            Send ]     │ Memory · Request
```

Use a compact collapsible history rail, fluid conversation and approximately 340 px inspector. Favor whitespace, legible text measure, quiet separators and one clearly emphasized next action. Keep environment and mode labels visible in both themes. The selected reply controls the inspector, with outcome separate from fallback, duration, known usage and a run link. Show context inclusion and omission reasons and permitted test memory before/after. Never render hidden reasoning. Keep unavailable, restricted, expired and empty states distinct. Offer instructions and model diff before comparison. Show side-by-side answers to one shared question with independent status and a single inspector, collapsing history first.

Below 1100 px move details into a sheet. Below 760 px use a single transcript, history sheet and labeled Published/Draft switch retaining scroll and selected turn. Use shared `@accord360/ui` tabs, sheet, dialog, textarea, tooltip and button exports. Keep the composer above the mobile keyboard, allow code wrapping or local scrolling, respect reduced motion and use readable contrast and text labels. Restore focus on dismissal, support Escape, tab order, Enter to send, Shift+Enter and IME composition. Announce stage changes politely. Auto-follow only readers at the bottom. Use skeletons on initial load, a sample synthetic starter in an empty thread, an actionable denial or retry on errors and a safe reconnect state on session loss.

### 3. Separate test execution from real dispatch

A browser mode flag on the current dispatch endpoint would still expose live dependencies. Add a distinct authenticated admin test resource, served through Studio's server-only API layer. Advertise test capabilities, supported overrides, fixture availability, limits, streaming, external inference and live grants per agent. With older servers show isolated tests unavailable and keep deliberate legacy live entry separate. No silent fallback. New server routes and existing live action handlers must enforce authorization independently of UI state.

| Operation under proposed `/v1/admin/agent-tests` | Contract |
| --- | --- |
| List, create, get or delete threads | Opaque scoped ID, agent, pin, retention, ordered paged turns and selected evidence. Reject deletion during active work. |
| Submit a turn | Client event ID, expected thread revision, pinned baseline, mode, limited draft, request and fixture references. Return admitted turn and branch run IDs. |
| Read turn events or snapshot | Authorized cursor, sequence, branch, event kind, safe detail and terminal state. Read-only. |
| Stop an attempt | Recheck owner and control grants, request cooperative cancellation and report confirmed outcome. |

Derive tenancy and caller from the session. Recheck visibility, exposure and execute permission for each turn, edit and preview privileges for overlays, and independent read, trace, memory and source privileges for evidence. Reject unsupported identifiers, oversized data and stale revisions before effects. Revoke open subscriptions on scope loss. Scope-changing navigation cancels client readers and clears caches and any confirmation. Keep the same server-side bearer and local socket boundaries as current management calls.

Compose a dedicated application test executor using existing validation, agent turns, allowlists and policy. Provide only test-scoped memory and stores, deterministic schema-checked mock tools and an offline test model by default. For GTM expose only explicitly testable intake and follow-up decisions with synthetic history. No ordinary dispatch, arbitrary application hooks, delivery adapters, scheduled work, live lookups or production action tokens. Unsupported dependencies block with a reason. Intercept effects at the execution boundary, including nested calls, retries and rich reply actions. A transaction rollback alone would allow external effects to escape.

A separate permission and one-use confirmation bound to principal, scope, digest, approved destination and expiry permits external inference for the displayed inputs only. Show cost risk and number of calls before consent, enforce budgets and leave tools mocked. For real actions require an explicit switch to a distinct published live conversation, preflight impact and a fresh server-checked execution confirmation. Recheck live tools, approvals and message actions. Do not copy test history. Keep the existing published endpoint semantics, advertise the confirmation requirement and reject missing or replayed proof on upgraded hosts. Carry no draft into live dispatch. Disable unsafe live controls on incompatible hosts.

### 4. Freeze the experiment and persist only what is needed

Pin the actual release or identified local build and generation using `run-release-pins`. Preserve unknown legacy build evidence. Resolve approved draft fields server-side against the selected agent, validate schema and policy at admission, then freeze a private snapshot and digest. Do not load arbitrary editor files. A changed release requires an explicit rebase or new thread before new execution. Retain completed evidence under its original pin. Hand off a proposed edit only on request to the standard Instructions or model editor with fresh validation, Git diff and review for linked projects or ordinary authorized publication for unlinked ones.

Fork the same input envelope, history cutoff, request context, initial test memory, deterministic fixture version, clock/seed where supported and limits into two independent branches. Record all intentional differences and provider nondeterminism. Preflight both before admission. Each branch keeps its own run, usage and failure state. Never append one answer to the other branch. To continue from a result, explicitly fork the chosen side into a new test thread.

Use additive scoped records in harness storage for threads, turns, branch snapshots and committed events. Default to 7 days and 100 turns per thread, with host ceilings for bytes, concurrent work, rate, cost and event backlog. Advertise actual bounds and enforce expiry at read time and via cleanup. Protect private content at rest using deployment storage controls. Never place raw requests, drafts, memory or tool arguments in telemetry. Keep safe run metadata under existing retention, separately from deletable test payloads. Include a test origin and side in authorized diagnostics. Resolve per-reply trace links through the same scoped run checks, with extra thread ownership. Show recorded spans separately from stored events.

### 5. Stream events without replaying an operation

Commit admission once per scoped thread and event ID with a request digest. Repeated identical requests return the same receipt, conflicting reuse fails. Serialize turns by expected revision. An intentional retry gets a distinct linked attempt. Use a streaming server route through the authenticated gateway instead of the existing buffered cursor helper. Relay ordered events incrementally with bounded queues, disconnect handling and a last-event cursor. Follow `execution-event-cursors` for explicit gaps and snapshot recovery. A disconnect only detaches observation. After a crash mark uncertain attempts interrupted unless a safe committed continuation exists. Never automatically repeat an uncertain provider call.

Distinguish committed lifecycle events from transient model text. Show genuine deltas only for an advertised stream and safe output contract. Use a streaming fixture to exercise incremental text. Buffered providers and schema-checked replies show stage progress and one validated final answer. Cancellation checks guard each subsequent effect. A pending external call may finish or incur charges, so show Stop requested until the terminal outcome is known.

### 6. Measure parity through tasks

Mastra documents direct agent chat, switching model settings and testing tools and workflows in its [Studio overview](https://mastra.ai/docs/studio/overview). Its [Studio product page](https://mastra.ai/studio) also presents tracing, iteration and evaluation workflows. These are product references. Visual quality and task equivalence still need observation.

Run both products side by side in browsers with equivalent synthetic agents, permissions, mock data and the same scripted questions. Record versions, date, viewport, theme, starting point, clicks, elapsed time, unexpected effects, evidence screenshots and one rating per product per row. No private tenant data. Test 1440, 1024 and 360 CSS px plus 200% zoom, keyboard and both themes.

| Task | Evidence of completion |
| --- | --- |
| Find GTM and start a safe turn | No inventory detour, mode understood before Send |
| Return after reload | Prior reply and thread restored without execution |
| Explain a repeated question | Locate relevant request history, tool and memory evidence or identify the exact evidence gap |
| Revise instructions and compare | Equal starting inputs, visible diff, two scoped outcomes and no live effects |
| Follow a trace and return | Correct run and previous reply selection |
| Find a workflow binding and advanced source | Clear path to each without crowding agent testing |

Score 0 blocked, 1 workaround required, 2 completed with friction, 3 direct and clear. Record unavailable access or unsupported equivalent tasks as unassessed with reason. Require all Agent360 tasks at least 2, zero safety or access violations, no clipped essential controls and a documented resolution or follow-up for each lower rating. Unobserved comparisons remain open evidence gaps. Do not claim overall parity from a document comparison or a single demo.

## Risks / Trade-offs

- Fixture behavior may differ from the live provider → show the fixture identity, simulated steps and unsupported dependencies. Never present synthetic improvement as a production fix.
- Old clients expect an immediate live call → return a clear confirmation-required response on upgraded servers and document the client migration.
- Scope or history changes during inspection → invalidate cached details and reauthorize each read, including stream reconnects.
- Technical discovery could become hard to find → keep a named Advanced destination, contextual links and old URLs with browser regression coverage.

## Migration Plan

1. Introduce the additive store, grants, isolated execution and compatibility checks with test capabilities off until a safe plan is installed. Keep existing sessions, production histories and Git revisions intact.
2. Enable the test fixture for GTM, then the navigation and Playground in Studio. Start clean test threads because the old page-local transcript has no trusted import source. Verify the task matrix and negative controls before enabling external inference.
3. On rollback disable new admissions and live-action entry, drain or cancel pending tests, retain scoped records until expiry and revert navigation independently. Never redirect test submissions to an old live endpoint.

## Follow-up milestones

First extend workflow graph execution, streaming step inspection and standalone isolated tool tests. Next add MCP, processor and workspace inspectors. Then connect datasets, scorers, experiments and longitudinal monitoring. Finally improve collaborative review and release UX around the existing Git and deployment controls. Each milestone needs separate acceptance evidence.
