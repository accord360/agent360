# Tasks

## 1. Typed uses

- [ ] 1.1 Implement the public role builders and mapping validation. Table-test all six function, agent and workflow placements, tool-to-step and step-to-tool reuse, alias conflicts and invalid projections.
- [ ] 1.2 Extend agent requests with negotiated input and result contracts. Test two concurrent uses, direct calls, unsupported models, invalid outputs and retry pinning.

## 2. Execution and recovery

- [ ] 2.1 Integrate the host, receipt and parent-child records. Test a workflow → agent → workflow approval across restart, duplicate callbacks, distinct paths through a shared definition, narrowed grants and ambiguous outcomes. Reuse one callable across two paths and reject credential propagation through child calls, copied placements, argument maps and retry data.
- [ ] 2.2 Enforce cumulative limits and cancellation with cyclic graph, depth, deadline and fan-out fixtures.

## 3. GTM proof

- [ ] 3.1 Bind both GTM paths to one workflow, update the review handoff and verify the 300/299 boundary, invalid input and evaluation counts offline.
- [ ] 3.2 Document typed examples, migration and trace inspection in the authoring and GTM guides. Run SDK, application and GTM regression suites including prior releases.
