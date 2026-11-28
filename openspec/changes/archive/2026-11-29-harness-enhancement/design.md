# Bootstrap and function-based authoring

## Final design

`packages/adapters/src/bootstrap` resolves settings and mode selection, opens or accepts storage,
applies trusted identity/linking policy, assembles the application and launches its
chosen adapter. `packages/adapters` owns bootstrap alongside `incoming::api`, `incoming::cli`,
`outgoing::slack_web` and shared transport contracts. Runtime and core never depend
on bootstrap, adapters, SDK or macros. SDK is the normal developer facade.

Settings remain typed, declared before construction, selector-first and redacted.
Discovery/templates do not read live credentials or open services. Typed overrides
precede the supplied environment and safe defaults. Invalid active fields aggregate
before construction. Existing low-level adapter startup and supplied storage remain
available. Per-agent Slack requirements, callbacks and reply ownership remain isolated.

All authoring macro implementations live in the proc-macro crate `packages/macros`.
Application supplies schema/registration/runtime support. Attributes remain on
callable executable functions and expose explicit register/metadata companions.
Workflow functions execute graph entries; explicit registration supplies topology.
AgentOptions includes policy beside model/resources. There is no top-level policy
list or runtime policy map: dispatch reads the policy on the registered agent.

The GTM agents application's application.rs is its configuration index. Handler and
provider/delivery bodies stay modular. User-approved renames and graph-v2 entry
validation intentionally supersede the old Sales compatibility promise; no automatic
migration is claimed. Current compatible state, payload translation, identity scopes,
deduplication and approval continuation remain required and tested.

## Verification

SDK settings/launch tests cover grouped redacted preflight, precedence, generated
block preservation, declaration injection, no service side effects and trusted linking.
SDK authoring tests and compile-fail doctests cover schemas, explicit registration,
owned policy, invalid providers/missing arguments and unsupported signatures.
Adapter fixtures cover HTTP/SSE, Slack callbacks, manifests and per-connection isolation.
GTM agents terminal tests cover launch, typed qualification and SQLite reopen.
## Accepted reconciliation — 2026-11-29

The user subsequently approved GTM agents (plural), a central application declaration
with modular executable functions, function-attached attributes implemented only in
`packages/macros`, agent-owned policy, explicit `triggered_workflows`, adapter-owned
bootstrap exposed by SDK and incoming/outgoing adapters. These decisions supersede the
older package locations, separate policy map and category-collection layout.
Sales and singular GTM identifiers, old environment names and version-1 graph
checkpoints are intentionally not aliased or automatically migrated. Existing
credentials and unrelated configured values are preserved when renaming env keys;
existing stored data is retained. Current compatible state must still reopen.
HTTP Events is the current live transport; Socket Mode remains an optional
implementation requiring separate live acceptance, not a claimed production result.
