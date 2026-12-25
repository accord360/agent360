# Implementation tasks

## 1. Structured working memory

- [ ] 1.1 Define the memory contract around `Memory::recall(Scope, Query, Limit) -> Context`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/dispatch.rs`.
- [ ] 1.2 Implement the behavior to version scoped working facts and enforce explicit write, edit, retention and deletion policies independently of message history. Verify with a regression test that when a user deletes a fact referenced by a derived thread, subsequent recall excludes that fact in both scopes.
- [ ] 1.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Prevent cross-resource recall and enforce deletion on clones.

## 2. Provenance-preserving compaction

- [ ] 2.1 Define the observation contract around `Compressor::compact(ThreadRevision) -> SummaryRef`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/dispatch.rs`.
- [ ] 2.2 Implement the behavior to pin each bounded summary to source revisions and authorization scope. Verify with a regression test that when a source is deleted while compaction runs, the stale summary cannot be published or served.
- [ ] 2.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Pin provenance and invalidate summaries after source deletion.

## 3. Scoped nearest neighbors

- [ ] 3.1 Define the vectors contract around `VectorIndex::search(ScopedEmbedding, Filter) -> Hits`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/storage/src/lib.rs`.
- [ ] 3.2 Implement the behavior to validate embedding dimensions and restrict candidates by authorized namespace before ranking. Verify with a regression test that when a forbidden record is closer than the best permitted hit for a one-result query, the permitted hit wins without revealing the forbidden record.
- [ ] 3.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Reject dimension mismatch and apply scope filters before top-k.

## 4. Cited document retrieval

- [ ] 4.1 Define the knowledge contract around `Knowledge::retrieve(AuthorizedQuery) -> CitedHits`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/dispatch.rs`.
- [ ] 4.2 Implement the behavior to version ingestion, chunking and embedding and return ranked excerpts with authorized source citations. Verify with a regression test that when access is revoked between indexing and retrieval, neither the result nor its citations reveal the revoked source.
- [ ] 4.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Revoke document access after indexing and return no stale chunks.

## 5. Integrated acceptance

- [ ] 5.1 Run an offline integration fixture and assert that when an authorized user searches an indexed document with a matching passage, the answer cites the matching authorized chunk and source revision.
