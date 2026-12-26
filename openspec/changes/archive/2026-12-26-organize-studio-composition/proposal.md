# Proposal

## Why

An inventory named Advanced forces developers to know internal implementation categories before they can answer what to reuse and whose account it will access.

## What Changes

- Replace Advanced with named Agents, Workflows, Tools and MCP Servers collections and Project Settings for source, review, deployment, connections and the technical catalog.
- Place tool assignments, skill and MCP access, model and memory choices with agents. Keep steps and bindings within Workflows.
- Explain transitive requirements and effective access. Configure the trigger's User or System identity. Distinguish Connected Apps, MCP servers and downstream access. Show missing permissions and affected paths. Offer per-placement parent, root or alternate system connections only in System mode. Permit authorized developers to review an exact shared service operation in User mode. Show its origin and limits separately from the initiating user and personal dependencies.
- Distinguish app and server registration, connection setup and active accounts, including developer-defined integrations.
- Preserve the isolated Playground, existing editors, run diagnostics, release controls, permissions and bookmarks. Verify accessibility, responsive behavior and task completion against a Mastra fixture.

- Remove standalone Registry navigation. Show reusable events within channel wiring and instances under Workflows.

## Capabilities

### New Capabilities

### Modified Capabilities

- `studio-configuration` — Revise technical navigation and add contextual composition and execution access review.

## Impact

Depends on changes 1–6 in the [series](../2026-12-26-unify-component-definitions/design.md#delivery-order-and-ownership) and the completed `build-studio-agent-playground` navigation delta. This is a Studio and typed gateway change. It adds no independent credential manager or write authority.
