# Tasks

## 1. Settings and limits

- [x] 1.1 Add a comparison helper keyed by component and field. Test additions, removals, nulls, reordered objects and hidden or incomplete values.
- [x] 1.2 Explain and highlight differences in SettingsComparison. Extend settings-comparison.test.tsx for verified, local, drifted, checkout, draft and unavailable candidate states.
- [x] 1.3 Pair the configured maximum with the effective ceiling in agent settings. Test GTM eight configured/four effective separately from eight candidate/four running and absent ceiling evidence. Verify historical pins remain unchanged.

## 2. Navigation, permissions and readability

- [x] 2.1 Group existing eligible agent tabs and remove duplicate shortcuts in CatalogPage. Test group order, hidden destinations, legacy links and unchanged workflow navigation.
- [x] 2.2 Share navigation with Playground. Extend playground-browser.mjs to verify direct entry, Back, refresh, a single chat heading, denied access and keyboard navigation on mobile and desktop.
- [x] 2.3 Add contextual action explanations and review or administrator guidance. Test mixed edit, preview, publish, execute, trace and source rights, missing bindings, stale state and revoked access with no protected links or writes.
- [x] 2.4 Apply scoped helper styles. Measure computed size and contrast against the delta thresholds in both themes and verify stacked settings without horizontal scrolling, wrapping, focus and non-color cues at 320 CSS pixels and 200% zoom.

## 3. Tools and runs

- [x] 3.1 Resolve permitted tool descriptions alongside assignment state. Extend tools.test.ts for missing metadata, hidden definitions and generation mismatch without relaxing assignment validation.
- [x] 3.2 Add optional source matching and applied-filter acknowledgement in the harness and forward source through Studio API. Test combined filters across pages, missing sources, invoked agents, denied requests and unchanged unfiltered queries in Rust and gateway contract tests.
- [x] 3.3 Add the agent source control, reset pagination and handle older servers. Extend runs.test.tsx for clearing filters, stale responses, unsupported filtering and empty matches.
- [x] 3.4 Summarize runs with available failure context. Test safe fallback rows, partial diagnostics and permitted inspection without fetching raw content for the list.

## 4. Tests and versions

- [x] 4.1 Show target, batch size and potential charges before live confirmation. Test cancellation makes no execution request and missing pricing produces no numeric estimate.
- [x] 4.2 Separate suite counts and associate case details with execution evidence or the requested base. Test stopped suites, assertion failures, errors, missing version evidence and a later publication.
- [x] 4.3 Add read-only two-version comparison and optional publisher and time labels. Test historical pairs, absent attribution, hidden fields and readers without restore grants.
- [x] 4.4 Review restore against the current agent and environment with removed fields and generation impact. Test cancellation, stale and incomplete revisions, incompatible changes and preservation of unrelated agents in isolated fixtures.

- [x] 4.5 Surface authorized publication metadata for existing PostgreSQL history. Test generation matching, self and other publishers, absent records and restricted history without exposing raw audit identifiers.

## 5. Integration checks

- [x] 5.1 Run bun run typecheck, bun test and bun run build in apps/studio-web. Walk through Configure, Evaluate and Govern with synthetic reader and publisher accounts and verify scope changes clear restricted details.
- [x] 5.2 Run repository Rust formatting checks, strict workspace Clippy and locked workspace tests for the query changes. Verify strict OpenSpec validation still passes.
