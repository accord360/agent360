## Why
Per-operation logs duplicate trace data and negative run-relative offsets obscure the order of early trigger activity.

## What Changes
Emit safe milestone and diagnostic records, distinguish old signals, and provide a shared clock and interactive hierarchical trace viewer.

## Capabilities
### Modified Capabilities
- `platform-observability` — run inspection and application logs

## Impact
Core telemetry, runtime and integration instrumentation, local and Victoria projections, OTLP export, Studio API and run views. Additive PostgreSQL and SQLite migrations create conversation and message metadata tables and a scoped run association view. Existing canonical state and historical telemetry remain unchanged.

## Operational overview and investigation
Lead Studio with an authorized operational dashboard. Use one explicit window for run health, volume, latency distributions and harness activity. Retain catalog access, make quiet projects navigable and connect a dense runs table to span and log investigation. Extend the existing runs search contract without accepting arbitrary telemetry queries.

## GTM run evidence
Show the retained question, workflow steps, model attempts, ordered tool activity and final answer together above run views. Correlate new records at their source. Keep private text separate from diagnostics and telemetry.

## Trigger-to-outcome traces
Extend identifiable spans beyond GTM across message, webhook and scheduled workflows, including registered integrations, retries, resumption and delivery where observable. Sessions remain out of scope.

## Relational conversation references
Add indexed, caller-scoped conversation, message and workflow-run relationships in PostgreSQL and SQLite. Keep canonical content and retention unchanged. No Sessions UI.

## Selected span attributes
Expose retained, approved span and resource attributes alongside context. Search canonical keys and typed values in the inspector independently of span navigation.

Include authorized message text in the selected inspector only where exact correlation exists. Make zero recorded tool activity distinguishable from unavailable activity.

Run synthetic GTM examples through registered local tools to provide inspectable demonstration traces.

Support group filters, withheld counts and approved step, model and tool evidence for exact correlated spans without exporting conversation payloads.
Show only root traces at the top level. Keep authorized children in Related runs within details.
Keep the root browser search and filter controls compact and responsive, with active selections and bounded menus.
Record a boolean `agent360.key_step` attribute and provide a Key steps trace filter for new and older runs.
Keep run pagination aligned with results and provide keyboard navigation and direct page entry for long lists.
Keep the native page-size select and inset a single decorative chevron at every page size.

## Execution graph
Show the selected step’s authorized input and output alongside each recorded attempt, including visits recorded before span IDs.
