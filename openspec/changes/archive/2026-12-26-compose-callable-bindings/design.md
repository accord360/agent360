# Design

## Context

`packages/sdk/src/authoring.rs` and `packages/sdk/src/sequence.rs` expose typed calls. `packages/core/src/platform.rs` distinguishes tool, agent and workflow calls. The GTM tool in `apps/examples/gtm-agents/src/agent360_src/tools/qualify_lead.rs` currently appears directly in both agent and intake code.

## Goals / Non-Goals

**Goals** — Provide a small public Rust composition API on the named project API from change 1. Keep existing delivery, approval and retry semantics.

**Non-goals** — No arbitrary script mappings, workflow control exported to a model, automatic grants or new integration clients.

## Decisions

### Bind by reference

Offer `definition.as_tool(id)` and `definition.as_step(id)` over a shared use builder. A tool or step can expose its underlying callable reference for a new, independently authorized use. Require a stable alias, human description and typed adapters or bounded declarative field maps. Validate source, mapped target and returned projection at registration and execution. Wrapping a tool handler directly would bypass its policy.

### Negotiate once

Use fixed `I → O` for functions and workflows. For agents provide a direct input enum and `output::<O>()` or text default. Persist the selected envelope, schema fingerprint and model capability requirements with each use and logical invocation. Reuse `packages/application/src/agent_schema.rs` and `model_loop.rs` for capability and output checks. Reject unsupported shapes before invocation and classify invalid output separately from transport failures.

### Route all uses through the existing host

Compile references to the normal dispatch path. Intersect owner, definition, binding and active caller grants. Check static cycles and enforce remaining root budgets at every edge. Carry the complete stable path of placements for downstream connection resolution. Separate repeated occurrences from configuration and keep path policy on the triggering route so that one definition can serve both User and System. Link the logical parent occurrence to a child run and persist its receipt before resuming the caller. Distinguish failure, approval, cancellation and uncertain delivery. Never blindly retry an uncertain effect. For User execution, carry subject and stable path into the host. Resolve each exact operation independently. Do not forward a parent's lease, shared selection or privileged results outside authorized resource boundaries. Rebinding a callable creates a new placement requiring its own review.

### Keep GTM logic in one function

Move the existing typed calculation into a function step of `qualify-lead`. Bind the workflow under the existing agent alias `qualify_lead` and at the intake node. Pass verified, scope-bound results to sales review with the redundant tool disabled there. Preserve existing thresholds and the separate opt-in report workflow.

### Reduce mechanical authoring

Keep the project declaration as the selection point. Let the SDK infer mechanical source paths from module registrations where unambiguous. Reuse existing optional attribute macros and typed graph helpers. Factor shared runtime settings into one project helper. Keep handlers only for actual behavior, including verified follow-up. Preserve explicit IDs, topology, security, per-agent limits, routes, source mappings and API compatibility. Compare explicit and concise registrations before regenerating source evidence.

### Cover every registrable kind

Use a project! macro to select each component in GTM project.rs and a register! macro for existing builders, both expanding to ordinary typed methods. Cover function, workflow, agent, skill, Connected App, MCP server, qualified operation, tools, steps, bindings, triggers and each supporting resource. Keep specialized typed handler attributes. Every registration remains explicit at the composition root. Expansion must not scan, embed credentials, infer grants or bypass validation. Compare equivalently authored projects and negative cases.

### Reusable trigger presets

The registration macros forward explicit channel event preset selections and route placements through distinct builder methods. The root includes runtime wiring without advertising each row as reusable.

## Risks / Trade-offs

- Aliases could obscure causality → retain definition, use and execution references in traces.
- Retrying a mapped input after an edit could diverge → pin mapping and reject mismatched receipt hashes.

## Migration Plan

Ship adapters for existing typed tools and workflow steps first. Roll out the GTM graph in a new release with old receipts readable. Restore the previous release for new admissions while pinned executions drain.

Use the same live named lookup paths as the project and application. Resolve the callable body of a reusable step, never its enclosing graph's control flow.

Execution context borrows the trusted host, pins the root subject, project, release, lineage, eligible child placements and remaining budget. Rehydrate from trusted run state after restart. Only expose scoped selectors and dispatch. Do not serialize host access, global state or credentials.
