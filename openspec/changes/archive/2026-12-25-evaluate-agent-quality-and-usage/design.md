# Reproducible evaluations and usage reporting

## Context

Agent outcomes and stable run IDs. Start offline scorer fixtures early. Preserve diagnose-harness-runs ownership of the GTM telemetry deployment.

| Family | Current evidence at 50e889e | Proposed Rust boundary |
| --- | --- | --- |
| [observe](specs/platform-observability/spec.md) | [Structured signals, OTLP export and private queries](../../../../packages/adapters/src/observability/otel.rs) | `Diagnostics::query(Scope, Window) -> Report` |
| [dataset](specs/evaluation-datasets/spec.md) | [Versioned component configuration](../../../../packages/storage/src/catalog.rs) | `Experiments::start(DatasetRevision, ReleaseId) -> ExperimentId` |
| [eval](specs/agent-evaluations/spec.md) | [Interactive component tests and fixtures](../../../../packages/application/src/studio_test.rs) | `Scorer::score(Case, TraceView) -> Score` |
| [cost](specs/usage-accounting/spec.md) | [Model usage metadata and operation metrics](../../../../packages/core/src/telemetry/metrics.rs) | `UsageLedger::record(UsageId, PriceVersion) -> Charge` |

## Goals / Non-Goals

A successful workflow can still give a bad answer. Teams need comparable outcomes, trace evidence and reliable usage totals. Scope is limited to the listed operations. Signatures illustrate ownership. Vendor selection, wire stability and compatibility with untested implementations remain open.

## Decisions

Pin sanitized cases and scorer revisions to a release. Collect authoritative usage separately from sampled diagnostics. Compare against a baseline only when inputs and scoring rules match.

Begin with synthetic GTM cases for one qualification call, a follow-up with zero repeat calls and a malformed provider response. Store results by experiment, case and scorer revision. Allow retries to replace incomplete attempts without doubling totals. Accept only filtered diagnostic references and keep scoring independent of exporter availability. Store price and currency with each charge and partition totals by currency.

First end-to-end fixture — when a synthetic qualification case expects exactly one tool receipt and produces one, the deterministic scorer records a pass linked to the pinned case and release.

## Risks / Trade-offs

Trace sampling creates gaps. Represent missing evidence explicitly and keep evaluation fixtures independent of telemetry retention.
