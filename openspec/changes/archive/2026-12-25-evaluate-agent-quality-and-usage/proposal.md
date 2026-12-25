# Reproducible evaluations and usage reporting

## Why

A successful workflow can still give a bad answer. Teams need comparable outcomes, trace evidence and reliable usage totals.

## What Changes

- Correlate stage, duration, reason and fallback independently of workflow completion under bounded export.
- Version sanitized cases, expected outcomes, release and scoring configuration for reproducible experiments.
- Record deterministic and optional model-based scores with scorer revision, explicit errors and skipped cases.
- Deduplicate usage by operation and compute totals from pinned price revisions with explicit unknown charges.

## Capabilities

### New Capabilities

- `evaluation-datasets` — Immutable experiment inputs.
- `agent-evaluations` — Comparable evaluation results.
- `usage-accounting` — Versioned usage ledger.

### Modified Capabilities

- `platform-observability` — Diagnostic outcome correlation.

## Impact

Agent outcomes and stable run IDs. Start offline scorer fixtures early. Preserve diagnose-harness-runs ownership of the GTM telemetry deployment.

Affected boundaries include `packages/adapters/src/observability/otel.rs`, `packages/storage/src/catalog.rs`, `packages/application/src/studio_test.rs`, `packages/core/src/telemetry/metrics.rs`. See the [roadmap](../../../../docs/mastra/roadmap.md) for scope and order.
