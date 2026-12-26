# Tasks

## 1. Typed uses

- [x] 1.1 Implement the public role builders and mapping validation. Table-test all six function, agent and workflow placements, tool-to-step and step-to-tool reuse, alias conflicts and invalid projections. Verify named step and tool implementations selected once each in project.rs execute in both roles.
- [x] 1.2 Extend agent requests with negotiated input and result contracts. Test two concurrent uses, direct calls, unsupported models, invalid outputs and retry pinning.

## 2. Execution and recovery

- [x] 2.1 Integrate the host, receipt and parent-child records. Test a workflow → agent → workflow approval across restart, duplicate callbacks, distinct paths through a shared definition, narrowed grants and ambiguous outcomes. Reuse one callable across two paths and reject credential propagation through child calls, copied placements, argument maps and retry data. Test run-scoped named resolution through agent, workflow, step, tool and child calls, recovery and denied siblings.
- [x] 2.2 Enforce cumulative limits and cancellation with cyclic graph, depth, deadline and fan-out fixtures.

## 3. GTM proof

- [x] 3.1 Bind both GTM paths to one workflow, update the review handoff and verify the 300/299 boundary, invalid input and evaluation counts offline.
- [x] 3.2 Document typed examples, migration and trace inspection in the authoring and GTM guides. Run SDK, application and GTM regression suites including prior releases.

## 4. Concise project authoring

- [x] 4.1 Factor common agent defaults and reduce redundant handler and registration wiring using optional SDK helpers. Compare explicit and concise declarations for stable IDs, limits, differing surfaces and preserved behavior.
- [x] 4.2 Simplify GTM workflow, step, trigger and tool declarations where mechanically repetitive while retaining every explicit selection in project.rs. Verify graph topology, trigger security, source mappings and API compatibility and document before/after examples.
- [x] 4.3 Provide project! and register! for all registrable kinds. Use project! in GTM and compare against explicit builder declarations. Exercise equivalent builder and macro projects, negative checks and source ownership, and document coverage for all families and supporting resources.
- [x] 4.4 Test separate macro and builder registrations for trigger presets and concrete placements, retaining IDs and policy.
