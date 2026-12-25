# Implementation tasks

## 1. Structured working memory

- [x] 1.1 Define the memory contract around `Memory::recall(Scope, Query, Limit) -> Context`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/dispatch.rs`.
- [x] 1.2 Implement the behavior to version scoped working facts and enforce explicit write, edit, retention and deletion policies independently of message history. Verify with a regression test that when a user deletes a fact referenced by a derived thread, subsequent recall excludes that fact in both scopes.
- [x] 1.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Prevent cross-resource recall and enforce deletion on clones.

## 2. Provenance-preserving compaction

- [x] 2.1 Define the observation contract around `Compressor::compact(ThreadRevision) -> SummaryRef`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/dispatch.rs`.
- [x] 2.2 Implement the behavior to pin each bounded summary to source revisions and authorization scope. Verify with a regression test that when a source is deleted while compaction runs, the stale summary cannot be published or served.
- [x] 2.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Pin provenance and invalidate summaries after source deletion.

## 3. Scoped nearest neighbors

- [x] 3.1 Define the vectors contract around `VectorIndex::search(ScopedEmbedding, Filter) -> Hits`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/storage/src/lib.rs`.
- [x] 3.2 Implement the behavior to validate embedding dimensions and restrict candidates by authorized namespace before ranking. Verify with a regression test that when a forbidden record is closer than the best permitted hit for a one-result query, the permitted hit wins without revealing the forbidden record.
- [x] 3.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Reject dimension mismatch and apply scope filters before top-k.

## 4. Cited document retrieval

- [x] 4.1 Define the knowledge contract around `Knowledge::retrieve(AuthorizedQuery) -> CitedHits`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/dispatch.rs`.
- [x] 4.2 Implement the behavior to version ingestion, chunking and embedding and return ranked excerpts with authorized source citations. Verify with a regression test that when access is revoked between indexing and retrieval, neither the result nor its citations reveal the revoked source.
- [x] 4.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Revoke document access after indexing and return no stale chunks.

## 5. Integrated acceptance

- [x] 5.1 Run an offline integration fixture and assert that when an authorized user searches an indexed document with a matching passage, the answer cites the matching authorized chunk and source revision.
