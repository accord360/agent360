# Proposal

## Why

GTM can call a function tool and a graph can run a child workflow, but reusing a workflow behind a tool or adapting the same agent for two contracts still requires custom glue.

## What Changes

- Bind a function, workflow or agent as an agent tool or workflow step with its own description, mapping, contract and access restrictions. Keep any approved shared service use local to one operation on its configured path.
- Expose reusable step logic as a tool and use tool implementations as steps. Preserve graph-local control, per-placement dependency paths and policy.
- Support per-call agent input formats and requested structured results with immutable contracts for configured uses.
- Use the same qualification workflow from GTM and lead intake and preserve existing receipts and review boundaries.

## Capabilities

### New Capabilities

### Modified Capabilities

- `component-authoring` — Extend typed composition with role bindings, constrained agent invocation and nested execution.

## Impact

Depends on `unify-component-definitions`. Affects public authoring helpers, model negotiation, graph and turn execution, persistent receipts, GTM and recovery fixtures. Keep live service-backed operations unavailable until authorized.
