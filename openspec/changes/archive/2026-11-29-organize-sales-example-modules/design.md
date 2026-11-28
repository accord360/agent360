# Centralized GTM agents declaration and modular execution

## Design

The accepted configuration index is apps/examples/gtm-agents/src/application.rs.
It lists tools/providers, agent registrations including their policy, workflow
entries/topology/steps/reviewers, surfaces, triggers/triggered workflows, storage
capabilities, runtime releases, trusted identity and launch settings. Stable shared
keys remain grouped in constants.rs. The app entry point only calls SDK launch.

Executable functions remain in agents/, tools/, workflows/ and workflows/steps/.
Provider fixtures and Slack delivery behavior stay modular. Agent/tool/step/workflow
attributes attach directly to their executable functions, infer I/O once and expose
explicit registration companions. No global discovery or definition() wrappers.

The previous triggers/, services/, config.rs and startup.rs category design is
superseded: trigger declarations are central; storage/runtime/mode orchestration
belongs to bootstrap; concrete transport startup belongs to incoming/outgoing
adapters. Definition modules do not conceal separate policy lists or configuration.

GTM and HR reuse one answer handler. Their graph-v2 validation entries precede the
answer, which retains its explicit reviewer and node version. Resume reuses the
saved entry. Old main/0:answer and Sales keys are not automatically migrated.
The supported current answer checkpoint is main/1:answer. Current compatible runs
must reopen, and core application validation rejects duplicate/unresolved entries.

## Verification

GTM agents unit/terminal tests prove registration validation, per-agent policy,
workflow targets/reviewers, lead qualification and SQLite reopen across processes.
SDK tests prove typed generated contracts and approval continuation without replay.
Adapter fixtures and isolated loopback checks cover shared ingress, scoped manifests,
deduplication and delivery; live transport acceptance remains separately tracked.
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
