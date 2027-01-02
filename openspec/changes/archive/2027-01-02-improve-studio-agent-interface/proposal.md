# Proposal

## Why

An operator can see several values for the same agent setting without knowing which one controls the next run. The reported GTM Bot example has eight model calls configured and a ceiling of four. Operators also need to see what they can change, what a test exercised and what a restore would replace.

## What Changes

- Explain build source, candidate and running settings, highlight differences and distinguish configured limits from effective limits.
- Group agent destinations under Configure, Evaluate and Govern. Keep the same navigation accessible from the chat-only Playground and consolidate redundant shortcuts.
- Explain action-specific restrictions and offer applicable access guidance or source review.
- Pair tools with descriptions where available. Summarize runs and failures and filter agent history by source across pages.
- Make test outcomes, version evidence and possible charges visible. Let readers compare versions independently of restore, show available attribution and explain restore impact.
- Increase helper text size and contrast in both themes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `studio-configuration` — extend the existing agent detail experience, including its shared navigation, tests, history and configuration review.

## Impact

Primarily Studio Web and its tests. Agent run filtering may also require Studio API, harness and storage query changes. Optional publication metadata uses an additive catalog read of existing scoped PostgreSQL audit records, with no schema migration. Preserve existing Playground isolation, permissions, publication, runtime limits and saved data. No new access service, billing system or history backfill.
