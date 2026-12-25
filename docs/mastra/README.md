# Mastra surface and Agent360 Rust design

[Implemented Rust interfaces, tests and ownership for all 47 families](roadmap.md)

Review snapshot, 2026-12-23. Agent360 baseline `50e889e`. Start with the [product direction](../PRODUCT.md), [proposed design](../../openspec/changes/archive/2026-12-25-map-rust-capability-coverage/design.md) and [implementation checklist](../../openspec/changes/archive/2026-12-25-map-rust-capability-coverage/tasks.md). This is a research inventory. No proposed signature is a promise of compatibility.

## Find a capability

1. Search [inventory.csv](inventory.csv) by API label, path or group. The path without its initial slash is the join key. Keep case. Filter section to reference for the public reference alone.
2. Join [operations.csv](operations.csv) by page_id for method headings, field tokens, HTTP routes and gateway requests. The page label itself often names the API. Blank method lists can still describe callable APIs. Field tokens lose nesting, overloads, defaults and type constraints. Follow the URL for the contract.
3. Join [capabilities.csv](capabilities.csv) by family for 47 assessments, current evidence, proposed Rust boundaries, product phase and acceptance checks. Paths start at the repository root. A verification path may describe a boundary in source or documentation. Only a corresponding executable test can establish behavior.
4. Use [gateway.csv](gateway.csv) to crosswalk 28 operations by topic and verb/path. For 26 the two slugs differ. Redirect behavior is unknown. Look up model names separately in [model-ids.csv](model-ids.csv) by provider_page_id (8,253 table entries). A listing says nothing about credentials, pricing, availability or tested compatibility.

```sh
rg '^reference/agents/durable-agent,' docs/mastra/{inventory,operations}.csv
rg '^reference/(agents|workflows)/' docs/mastra/inventory.csv
rg -i 'approval|recovery|checkpoint' docs/mastra/capabilities.csv
```

## Interpret the historical baseline

The [official index](https://mastra.ai/llms.txt) contains 834 distinct entries across the four sections. The union with the official section exports has 1,206 paths. There are 808 in both, 26 index-only and 372 bundle-only. The reference landing page and all 463 children occur in both. Integrations have 183 entries including their overview. Docs add two bundle-only topics beyond the gateway differences. Models add 344 pages beyond the five index entries.

Of the 463 reference children, 87 have partial overlap, 252 have a missing equivalent at the assessed boundary and 124 are unverified. These are documentation counts. A family-level assessment is a starting point for investigation, with narrower overrides where evidence permits. Partial can mean only a nearby primitive. Missing means no equivalent was identified in the reviewed scope. Unverified keeps uncertain mappings and untested integrations visible. No score measures parity. Maturity uses title and introductory markers, with contains flags for narrower headings. Review migrations and legacy APIs separately. Unclassified carries no stability guarantee.

| Area | Existing boundary and evidence | Next evidence needed |
| --- | --- | --- |
| Agent and host | [SDK exports](../../packages/sdk/src/lib.rs), [builder](../../packages/sdk/src/builder.rs) and [host](../../packages/sdk/src/host.rs) expose prompt, chat, tools and run handles. [Facade tests](../../packages/sdk/tests/facade.rs) cover stateless prompts and isolated persistent chats. | Verify pinned configuration, scoped discovery and cancellation across hosts. |
| Generation | [ModelProvider::complete](../../packages/core/src/model.rs) returns a complete response. [Model loop](../../packages/application/src/model_loop.rs) validates tool batches. [Protocol fixtures](../../packages/providers/tests/protocol.rs) cover correlated calls and malformed responses. | Demonstrate incremental deltas, interruption and continuation per provider. OpenAI, Anthropic, Gemini and Bedrock evidence cannot be extended to every listed model. |
| Workflows | [Graph](../../packages/runtime/src/graph.rs) distinguishes pure, idempotent and reconciled effects. [Graph tests](../../packages/runtime/tests/graph.rs) exercise SQLite approval restart, joins and ambiguous effects. | Crash a model/tool turn between provider completion and result commit. Prove fencing and safe handling of unknown effects. |
| Delivery | [HTTP API](../API.md) exposes chat, run events and cancellation. [Adapter tests](../../packages/adapters/tests/platform.rs) cover scoped replay, disconnect and queued delivery recovery. | Verify cursor expiry, authorization after reconnect and independent execution ownership. |
| Context and protocols | [Dispatch](../../packages/application/src/dispatch.rs) supports remember, recall and surface links. [Configuration](../../packages/application/src/config.rs) registers [local MCP tools](../../packages/core/src/platform.rs). | Test retrieval isolation and wire interoperability separately. PostgreSQL storage alone provides no evidence of a vector contract. |
| Operations | [Catalog](../../packages/application/src/catalog.rs) supports edits, publishing and trace queries. [Observability](../OBSERVABILITY.md) describes private telemetry. | Test version pinning and restore without relying on retained diagnostic spans. |

### Why start with recovery

Mastra’s [DurableAgent](https://mastra.ai/reference/agents/durable-agent) distinguishes [resumable streams](https://mastra.ai/docs/agents/resumable-streams) from [execution checkpoints](https://mastra.ai/docs/harness/durable-agents). Durable publication alone gives no checkpoint guarantee. Engine defaults and snapshot policy matter. Recovery may repeat unsaved work. In Agent360, first declare adapter capabilities and scope observation, then test recovery with a lost worker. Reading output must never invoke a tool. A committed receipt must survive a restart. An unresolved external write needs reconciliation. Later phases can reuse these guarantees for delegation, managed operations, knowledge and sandbox integrations.

## Refresh and review

- Download the five HTTPS exports in [sources.csv](sources.csv), hash original bytes with SHA-256 and record the baseline commit. Avoid copying upstream page bodies.
- Parse Markdown links under Docs, Models, Integrations and Reference after the navigation preface. Record one-based index lines. Parse each bundle’s Source and Markdown pairs. Strip the origin, trailing slash and Markdown suffix for matching. Diff both sets before joining. Preserve renamed paths until reviewed.
- Recheck lifecycle markers and reassess changed families against exports and tests. For each bundled page deduplicate method-like headings, bold field labels followed by parentheses and HTTP table routes by page, kind and symbol. Resolve gateway pairs separately. Extract provider table model IDs separately. This snapshot has 706 method headings, 4,752 field tokens, 139 table routes and 28 gateway requests. Extraction is heuristic and does not enumerate every TypeScript export.
- Verify unique page IDs, exact source union, all operation and model foreign keys, local evidence paths and per-section counts. Review new or dropped operations and update the proposed acceptance criteria before changing assessment. Source membership was checked against exports. Individual live URLs and vendor services were not probed.
