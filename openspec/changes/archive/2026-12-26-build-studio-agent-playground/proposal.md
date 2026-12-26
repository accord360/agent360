# Proposal

## Why

A developer investigating why GTM asks twice for a seat count should be able to find the agent, inspect the reply and try a correction safely in one place. Today the project inventory leads with technical records, chat can dispatch real actions, and the offline prompt preview cannot demonstrate how a draft behaves across turns.

## What Changes

- Lead with Agents, Workflows, Tools and Runs & traces. Put Steps, Triggers and Triggered Workflows together under Workflows and keep all registered definitions, authorized source and review paths under Project → Advanced. Preserve bookmarks, permissions and existing editors.
- Add a conversation-first Playground on each eligible agent with private resumable threads, incremental progress, stop and retry, a model and instructions inspector, and evidence tied to the selected reply.
- Test the published version and a validated draft against equal inputs and independent state. Default to offline inference and mock tools. Require separate grants and intentional confirmation for external inference or live published actions.
- **BREAKING** Upgraded hosts require fresh confirmation for published live chat and message actions. Existing clients that dispatch directly must handle the confirmation challenge before retrying.
- Preserve Git, review, publication and release controls. A test cannot publish, apply source edits or activate configuration.
- Measure usability against Mastra Studio in a repeatable browser walkthrough, including accessibility, mobile layouts and the GTM follow-up regression. Keep the rest of Studio parity work separate.

## Capabilities

### New Capabilities

- `studio-agent-playground` — scoped test threads, isolated execution, comparison, streaming, inspection and explicit live boundaries.

### Modified Capabilities

- `studio-configuration` — change where Steps, triggered routes and the technical inventory appear, make common tasks directly accessible and preserve deep links and scoped discovery.

## Impact

Changes will span Studio routes, components and gateway, authenticated harness contracts, application execution, scoped storage and observability. Existing deployments need capability negotiation and an additive test-history store for restoration. Existing chat and preview remain distinct operations. No new SaaS or provider dependency is required for offline use. The first release targets registered chat agents and supported declarative edits. Workflow execution UX, standalone tool labs and general evaluation infrastructure follow separately.
