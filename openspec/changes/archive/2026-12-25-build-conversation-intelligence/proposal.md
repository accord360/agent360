# Context, retrieval and grounded answers

## Why

Agents need relevant context whose origin and permissions survive compaction, indexing and deletion.

## What Changes

- Version scoped working facts and enforce explicit write, edit, retention and deletion policies independently of message history.
- Pin each bounded summary to source revisions and authorization scope.
- Validate embedding dimensions and restrict candidates by authorized namespace before ranking.
- Version ingestion, chunking and embedding and return ranked excerpts with authorized source citations.

## Capabilities

### New Capabilities

- `memory-summaries` — Provenance-preserving compaction.
- `vector-retrieval` — Scoped nearest neighbors.
- `grounded-retrieval` — Cited document retrieval.

### Modified Capabilities

- `conversation-memory` — Structured working memory.

## Impact

Agent scope and transactional store revisions. Start working memory before embedding adapters.

Affected boundaries include `packages/application/src/dispatch.rs`, `packages/storage/src/lib.rs`. See the [roadmap](../../../../docs/mastra/roadmap.md) for scope and order.
