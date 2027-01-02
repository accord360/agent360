# Design

## Context

The existing studio-configuration spec covers direct links, agent assignments, scoped runs, published tests and atomic restore. The studio-agent-playground spec requires a single chat-only view. This change adds agent detail requirements within those boundaries. Findings come from source and fixtures, without accessing a live GTM environment.

## Goals / Non-Goals

**Goals**

Make the next run's configuration, permitted next action and evidence for prior executions easy to distinguish across local, linked and managed environments.

**Non-Goals**

Changing execution policy, persisting test results, introducing an approval inbox, creating price estimates from model names or changing the restore transaction.

## Decisions

### Compare settings against one running baseline

SettingsComparison already renders stage columns, drift, candidate states and effective limits. In packages/application/src/catalog/selection.rs, reviewed_values emits effective_limit only for a binding ceiling in the linked local or verified paths. The existing settings-comparison test uses four configured and three effective. The GTM example tests also cover a distinct four-running/eight-candidate case.

Explain build source as the build's supplied settings, candidate as a selected prospective build and running as the active release or local runtime. Use the same release state for desktop and narrow labels, including active releases without a commit identifier. Keep checkout and draft labels separate. Compare the union of permitted keys by stable identity and structured value against running. Distinguish absent, null, unavailable and redacted fields. Only treat missing fields as removals for complete snapshots. Keep the running ceiling near both the summary and source editor, and label the configured maximum even when comparisons are unavailable. Preserve drift warnings and historical pins. Pair the configured value with its own stage and attach the ceiling only to the running context. An eight-call candidate beside four running calls alone cannot establish a cap.

### Share navigation outside the conversation

navigation.ts provides a flat detailTabs list. CatalogPage returns Playground early and repeats Instructions, Tools and Surfaces shortcuts elsewhere. Derive groups from the same eligible destinations, retain visitTab and route identifiers, and share shell navigation before the chat branch. Use a compact keyboard-accessible selector at narrow widths. Keep direct collection entry and useful counts, removing duplicate links. Preserve the scoped Playground key and denied deep-link explanation.

Use existing rights, target eligibility, checkout state and server denials to explain each action. For example, evaluate edit, preview and publish separately for tool changes, match source review links to the current action, execute and approval for tests, and trace access for runs. Route permitted source changes to the mapped review flow. Give administrator guidance when there is no authorized link. Keep server enforcement and clear stale details on scope changes. Invalidate outstanding detail requests and clear the selected agent and its draft views on catalog refresh or selection change so a denied reload cannot leave earlier content on screen. Preserve unsaved-change guards.

### Summarize authorized records

AgentTools validates assignment identity and generation and returns name, key and enabled state. Join only visible matching tool metadata at that generation. The catalog input schema omits descriptions. Return the registered per-agent tool description as optional metadata on authorized agent-tool detail, after checking both references and the current snapshot. Keep it out of persisted configuration. Avoid unrestricted catalog fetches and per-row trace retrieval.

ComponentRuns already shows status, time, duration, workflow and source. Use these for a short summary and add safe reason, failed step or diagnostic context when returned. Global search accepts source but componentRuns, gateway.rs runs and admin.rs RunSearch omit it. Forward an optional exact source through that chain. Reuse studio_run_page's authorized predicate before ordering and slicing. Filtering a loaded page would miss matches and corrupt pagination. Preserve addressed and invoked agents and existing workflow scopes. A web event without a recorded reply surface has unknown source. Exercise it separately from an invocation that records Web. No storage migration is needed.

### Separate requests from results

AutomatedTests already confirms live effects and tracks per-case results locally, combining failures and errors in its final count. Derive separate totals from the current batch, retain the submitted generation with each result and expose the warning beside run controls. The Report and ExecutionFlow types do not guarantee a version or price. The current harness checks the published snapshot and pins Invocation.config_generation. Include that generation on returned agent reports after this check, including failed reports with recorded flow. Prefer this evidence for each case. Otherwise label the requested base explicitly. Preserve live tickets and cancellation.

### Compare without entering restore

AgentVersions shows prior change labels and a gated active-to-restore preview. The agent_versions response contains generation, release, completeness and permitted config. It does not supply publication author or time. Accept independently available, authorized publication metadata only. Git authorship and the current viewer alone cannot establish publisher identity.

PostgreSQL records a publication actor and timestamp separately in its scoped configuration audit. Add an optional catalog read for the returned agent generations only. Match exactly one publish event per generation, excluding reconciliations, draft saves and Git history. For full-catalog history readers return the time and an indicator when the verified caller matches the recorded publisher. No existing grant permits disclosing other actor IDs. Omit their identity and all audit subjects. Preserve history when attribution is unavailable, including backends without this capability.

Reuse the settings comparison rules with component and field keys, including keys present only on the active side. Default comparison to active versus selected, allow two historical selections and mark partial views. Restore always resets the baseline to current, rechecks eligibility and uses the existing confirmation and atomic publication path.

## Risks / Trade-offs

- Older harnesses may reject or ignore unknown filters. When a filtered request fails, keep All sources available and explain how to retry. Require explicit evidence of source filtering support, such as a response echo of the applied filter. On missing acknowledgement, discard that filtered response and offer unfiltered history with an explanation.
- Larger text increases density. Replace small muted helpers such as the 12px settings notes with scoped theme styles, wrap long values and stack labeled stage values for narrow agent panels so the running limit stays readable without sideways scrolling. Keep other table scrolling local. Verify both themes and zoom.
- Optional data may remain absent. Keep missing values neutral and avoid disclosing why a protected record is absent.

## Migration Plan

Deploy additive query support before enabling the client control. Existing clients omit the filter. Roll back the UI first if needed. No persisted settings, grants, URLs or version records require rewriting.
