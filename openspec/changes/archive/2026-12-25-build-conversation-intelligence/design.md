# Context, retrieval and grounded answers

## Context

Agent scope and transactional store revisions. Start working memory before embedding adapters.

| Family | Current evidence at 50e889e | Proposed Rust boundary |
| --- | --- | --- |
| [memory](specs/conversation-memory/spec.md) | [Caller-scoped history, explicit memory writes and bounded recall](../../../../packages/application/src/dispatch.rs) | `Memory::recall(Scope, Query, Limit) -> Context` |
| [observation](specs/memory-summaries/spec.md) | [Bounded message selection](../../../../packages/application/src/dispatch.rs) | `Compressor::compact(ThreadRevision) -> SummaryRef` |
| [vectors](specs/vector-retrieval/spec.md) | [Operational state storage](../../../../packages/storage/src/lib.rs) | `VectorIndex::search(ScopedEmbedding, Filter) -> Hits` |
| [knowledge](specs/grounded-retrieval/spec.md) | [Explicit memory facts only](../../../../packages/application/src/dispatch.rs) | `Knowledge::retrieve(AuthorizedQuery) -> CitedHits` |

## Goals / Non-Goals

Agents need relevant context whose origin and permissions survive compaction, indexing and deletion. Scope is limited to the listed operations. Signatures illustrate ownership. Vendor selection, wire stability and compatibility with untested implementations remain open.

## Decisions

Resolve grants before ranking. Carry source revisions through summaries, chunks and citations. Advance a deletion watermark synchronously and clean derived data asynchronously.

Keep working facts separate from inferred summaries. Retrieve by resource and thread, then enforce a context budget across facts and excerpts. Use a deterministic in-memory embedding fixture to compare any candidate backend with an exact authorized search. A rebuilt index becomes visible by revision swap after its grants are checked again. Source documents remain authoritative when the index is unavailable.

First end-to-end fixture — when an authorized user searches an indexed document with a matching passage, the answer cites the matching authorized chunk and source revision.

## Risks / Trade-offs

Filtering after approximate retrieval can expose inaccessible neighbors. Require scoped search or decline the query.
