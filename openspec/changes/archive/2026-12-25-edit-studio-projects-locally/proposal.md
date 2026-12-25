# Local Studio edits

## Why

A developer can already sync selected source files, but the standard Compose setup only reads a map. A confirmed prompt edit should produce a predictable local Git diff before any deployment is involved.

## What Changes

- Bind a single checkout and show the exact repository, project, branch and base in Studio.
- Plan, preview and explicitly apply authorized changes with stale-write protection. Preserve staged and unrelated work.

## Capabilities

### New Capabilities

- `local-source-edits` — Edit a GTM prompt, inspect the unstaged diff, rebuild, then observe a developer edit in Studio without losing a concurrent draft.

### Modified Capabilities

None. Existing behavior remains available to unlinked applications.

## Impact

Studio development writer, SDK discovery, GTM Compose and source-sync tests.

**Depends on** — None. Start here.
