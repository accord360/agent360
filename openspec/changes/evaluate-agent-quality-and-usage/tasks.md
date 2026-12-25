# Implementation tasks

## 1. Diagnostic outcome correlation

- [ ] 1.1 Define the observe contract around `Diagnostics::query(Scope, Window) -> Report`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/adapters/src/observability/otel.rs`.
- [ ] 1.2 Implement the behavior to attach authorized stage, duration, reason and fallback evidence to evaluation cases separately from workflow status and mark unavailable evidence explicitly. Verify with a regression test that when a successful turn uses fallback during exporter outage, the evaluation retains the workflow result and marks absent trace evidence unavailable without inferring normal behavior.
- [ ] 1.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Correlate run errors without secrets and survive exporter outage.

## 2. Immutable experiment inputs

- [ ] 2.1 Define the dataset contract around `Experiments::start(DatasetRevision, ReleaseId) -> ExperimentId`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/storage/src/catalog.rs`.
- [ ] 2.2 Implement the behavior to version sanitized cases, expected outcomes, release and scoring configuration for reproducible experiments. Verify with a regression test that when an operator edits a dataset after a run begins, the running experiment keeps its pinned inputs and the next revision is independently addressable.
- [ ] 2.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Pin the input revision and deduplicate retry results per case and scorer.

## 3. Comparable evaluation results

- [ ] 3.1 Define the eval contract around `Scorer::score(Case, TraceView) -> Score`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/studio_test.rs`.
- [ ] 3.2 Implement the behavior to record deterministic and optional model-based scores with scorer revision, explicit errors and skipped cases. Verify with a regression test that when a scorer times out and another case is skipped, neither appears as a low score and both counts are reported separately.
- [ ] 3.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Record skipped and errored cases separately from low scores.

## 4. Versioned usage ledger

- [ ] 4.1 Define the cost contract around `UsageLedger::record(UsageId, PriceVersion) -> Charge`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/core/src/telemetry/metrics.rs`.
- [ ] 4.2 Implement the behavior to deduplicate usage by operation and compute totals from pinned price revisions with explicit unknown charges. Verify with a regression test that when an unpriced model receipt arrives twice, one usage record appears and its cost remains unknown.
- [ ] 4.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Deduplicate billable usage and distinguish unknown cost from zero.

## 5. Integrated acceptance

- [ ] 5.1 Run an offline integration fixture and assert that when a synthetic qualification case expects exactly one tool receipt and produces one, the deterministic scorer records a pass linked to the pinned case and release.
