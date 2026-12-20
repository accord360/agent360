# Proposal

## Why

Developers currently learn separate conventions for SDK registration, graph
construction, startup, HTTP requests and terminal commands. Agent360 should
offer one documented way to perform each common operation, with advanced
configuration available when needed.

## What Changes

- Inventory public Rust exports, configuration, commands and HTTP routes.
  Classify each as primary, advanced, compatibility-only or a removal candidate.
  Compare the before and after inventories to demonstrate a smaller default API.
- Simplify model and provider selection, typed tools, agent execution, per-agent
  memory, workflow composition, approvals, delegation and run control.
- Compose storage, identity, channels, notifications, triggers, schedules,
  observability and service startup through one application configuration.
- Align common SDK, HTTP and CLI operations around stable identifiers, results,
  errors and permissions. Add concise HTTP chat input and grouped CLI commands
  while keeping existing callers and automation working.
- Update all runnable examples, their documentation and migration guidance.
  Include tested SDK, HTTP and CLI paths where each application supports them.

## Capabilities

### New Capabilities

- `public-api` defines shared conventions, HTTP and CLI contracts, operational
  controls, discoverability and compatibility across public interfaces.
- `agent-sdk` defines the small Rust entry point for models, agents, memory,
  workflows, storage, integrations and application hosting.

### Modified Capabilities

- `component-authoring` simplifies typed tools, steps and workflow registration.
- `example-app-organization` makes Echo Agent, GTM Agents and Workflow Lab
  executable migration references for their supported interfaces.

## Impact

Review packages/sdk, application, adapters, core, runtime, storage, providers
and macros, plus CLI consumers, Studio, Compose and all example applications.
Keep the current execution engine, data formats, Slack callback contracts
and existing public entry points. This change introduces no breaking removal.
Any later removal requires a separate compatibility decision and change.
