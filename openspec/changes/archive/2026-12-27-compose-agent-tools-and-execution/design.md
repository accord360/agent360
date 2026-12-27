# Design

## Context

The project registry currently resolves tool and processor IDs separately. LlmAgent::bind_tool handles a callable adapter owned by an agent and requires a single reference. Reusing it unchanged for a native tool would lose the tool's source. GTM's lead intake and optional report use the same qualification key. The host already exposes RunHandle::observe, decide and cancel. The observation journal pages committed graph events. It cannot reconstruct streamed response bytes.

## Goals / Non-Goals

Provide Rust-native behavior across the Agents guides and reference, including GTM integration. Retain the existing host, first-party execution loop and verified release policy. JavaScript package compatibility, broadening HR permissions and enabling generated code by default are out of scope.

## Decisions

### Compose at the agent

Proposed excerpt from the GTM factory, with existing settings, channels, limits, continuation and workspace grants retained around it.

```rust
LlmAgent::new("GTM Bot")
    .instructions(project_source!("agents/prompts/gtm.md"))
    .model_profile("flash-lite")
    .bind_memory(gtm_memory::definition()?)
    .tools([qualify_lead::attachment()])
    .processors([lead_qualification::attachment()?])
```

Generate a type-erased descriptor carrying the factory's original source, stable identity, description, typed schemas, effect and handler. Select these dependencies explicitly through agent selection. Compile supporting imports as needed without selecting arbitrary modules. Intern the same declaration across consumers and reject distinct factories claiming one key or repeated local names. Keep agent allowlists and workflow placements independent. Retain legacy tool(id), bind_tool and processor(id) paths. A global grant based on registration would expose qualification to HR.

Support context-aware typed handlers alongside existing single-input functions. Inject caller, workspace, cancellation and progress through a scoped context excluded from model schemas. Expose child agents and workflows through the existing bounded callable path. Keep credentials in host adapters.

### Generate through one turn

Offer generate(input), generate_object::<T>(input) and stream(input) with typed stream options on a resolved agent. Route all through common turn validation, stop predicates, budgets, memory and receipts. Derive the output schema from T. Use native structured generation when verified or an explicitly selected tool-free formatting pass charged to the same budget. Revalidate processed JSON and deserialize before success. Leave ordinary Slack and HR replies textual. Demonstrate typed qualification independently of the verified lead tool's authoritative decision.

Adapt the existing GTM model wrapper in its existing stage. Execute ordered normalizers, guardrails and custom processors before relevant reads, inference, effects and publication. Buffer complete values when a guard cannot decide on a prefix. Recheck tool arguments after processing. Keep mandatory host policy outside caller overrides.

### Pause and follow

Use separate approval and clarification states, each persisted against release, caller, thread, run, tool call, input digest and remaining limits. Commit a versioned continuation and schema before notifying readers. Consume a valid response atomically with a lease check. Resume at a named continuation with fresh permissions. Never rerun a handler prefix containing effects. Reconcile unknown external outcomes.

Use an output journal distinct from the existing graph cursor and ephemeral activity frames. Persist sanitized ordered chunks before fan-out with bounded retention, caller checks, explicit gaps and a snapshot path. Follow from the last sequence, drain backlog then wait for updates, checking the store again on wake to cover races. Readers on shared SQL storage use the same journal. Disconnect only detaches. Explicit cancellation uses existing run control. Capability-gate true deltas and identify final-only providers. Output replay alone cannot recover a crashed worker.

### Opt into code mode

Offer two explicit code tools. Run TypeScript in an isolated workspace backend with no ambient filesystem, process, secrets or network access. Run the resumable JavaScript subset in a version-pinned interpreter with serializable state and instruction metering. Use a narrow framed tool bridge and select separate tool subsets per program. Reject unsupported isolation at admission. The trusted local command runner cannot host untrusted programs.

Intersect grants with the live caller and agent at each nested call. Route every call through normal validation, approval, receipts and shared limits. Reject recursive code tools. Persist interpreter state at suspension with program digest, backend version, pending call and committed receipt references. Require a compatible checkpoint for resumption. Reject suspend-capable bindings on a backend lacking continuations. Use GTM's pure qualification tool in an opt-in batch example, with no code tool exposed on ordinary launches.

## Risks / Trade-offs

- Delayed first output under whole-response guards → document buffering and stream safe progress independently.
- Untrusted compute and checkpoint drift → enforce fuel, CPU, memory, deadline, output and tool limits, pin versions and test termination.
- Existing agent-sdk baseline references older Gemini and fixture profiles → preserve this branch's shared Flash-Lite choice and test-only fixtures under the active configuration change.
- Stored output can contain private content → enforce scoped access, retention and deletion separately from operational telemetry.

## Migration Plan

Ship additive APIs and versioned storage readers before enabling writers. Migrate GTM and renew source bindings. Keep the five named triggers, SDK launch, top-level identity and workspace declarations. Roll back by disabling admission, draining or pinning pending runs to compatible workers and restoring legacy registrations. Preserve existing receipts.

## Reference guides

[Agents](https://mastra.ai/docs/agents/overview), [tools](https://mastra.ai/docs/agents/tools), [structured output](https://mastra.ai/docs/agents/structured-output), [human review](https://mastra.ai/docs/agents/human-in-the-loop), [resumable streams](https://mastra.ai/docs/agents/resumable-streams), [guardrails](https://mastra.ai/docs/agents/guardrails), [processors](https://mastra.ai/docs/agents/processors), [code mode](https://mastra.ai/docs/agents/code-mode) and [PsychoScript](https://mastra.ai/docs/agents/code-mode-psychoscript).

## Behavioral audit

Baseline [mastra-ai/mastra at e6a699d](https://github.com/mastra-ai/mastra/tree/e6a699d373f680dbc07f0c46c717f721b1517555). Compare docs/src/content/en/docs/agents, reference/agents and packages/core/src/{agent,processors,loop}. Use observable behavior as the contract. A Rust equivalent must preserve caller isolation, failure and recovery semantics. Upstream tests serve as references. Run independent Agent360 fixtures.

| Upstream contract and source | Local implementation and acceptance evidence | Remaining comparison |
| --- | --- | --- |
| overview, agent, generate, agent.ts and agent.types.ts | SDK builder, generation.rs, project, tests/generation and named_authoring | dynamic options, metadata, callbacks, stop predicates, usage and model fallback |
| tools, listTools, listAgents, listWorkflows and networks | ToolRegistry, callable bindings, tests/bindings, receipts | client tools, projections, tool choice, custom frames and delegated approvals |
| structured-output and generate | model_loop, provider protocol and tests/generation | incremental objects, repair, evented schemas |
| processors and guardrails, processors/retry-budget.ts and provider-history-compat.test.ts | core processor, guardrails, generation and stream_turn | ordered API repair, transient request hooks, state, caches, signals, background work, guard callbacks |
| human-in-the-loop, listSuspendedRuns and durable/__tests__ | human.rs, HTTP and GTM tests/review | parallel suspension, delegated resume and listing |
| resumable-streams, durable-agent, stream-until-idle.ts and loop/test-utils/aimock/scenarios/abort-persistence.scenario.test.ts | application observation, SDK tests/messaging and bindings | retain visible partial text once, remote abort acknowledgment, partial objects, cross-worker leases |
| code-mode and code-mode-psychoscript | code_mode, tool_registry, mounted, bindings and GTM batch | richer control flow, connected tools, remote runtimes and compatible interpreter snapshots |
| channels, voice, skills, scorers, legacy generation and Inngest | channel adapters and mounted skills | verify each integration, compatibility method and default getter independently |

User processors retain registration order. Permit only the first matching repair, constrain changes to transient outbound data and debit each retry against both budgets. Never restart a visible stream or duplicate an effect. A policy abort prevents ordinary memory writes. Cancellation may retain only approved visible text under its original message identity. Distinguish these cases in tests. Keep untrusted programs isolated and reject missing capabilities.

### Scheduler handoff, interrupted replies and remote providers

Claiming a quiescent checkpoint advances its store revision. Decisions and the first execution update check that same revision atomically. Terminal redelivery reads the recorded result. Acknowledgment consumes the revision. Claims are private worker values and do not replace the verified caller. Running effects retain their existing recovery rules.

Standalone thread streams reserve the caller-scoped message ID before inference and commit only consumed bytes on explicit cancellation. Guarded streams keep the existing whole-response buffer. External TypeScript frontends use the workspace command capability, private receipts and a pinned transport. No tool handle is serialized to a remote worker. Connected calls keep the exact reviewed agent and tool placement, with the program digest in their receipt identity.
