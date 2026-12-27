# Proposal

## Why

GTM declares a qualification tool and a processor twice, once in project inventory and again by string in the agent. This makes it hard to see which operations an agent can perform. The SDK already validates tool calls and records decisions. Developers need those guarantees when composing agents, generating typed results, resuming a conversation or using tools from a program.

## What Changes

- Attach typed tools and ordered processors to agents alongside memory. Keep shared host configuration in project.rs. Migrate GTM and keep HR independent.
- Expose text, typed object and stream calls over one execution path. Let a human approve a pending effect or supply missing information to a suspended tool.
- Support reconnectable output and explicit cancellation. Add opt-in isolated code execution and a resumable interpreter for bounded tool orchestration.
- Target Rust-native behavioral parity with the full Mastra Agents reference, documentation, implementation and regression tests. Include provider repair, processor ordering, persistence on interruption, delegation, tool lifecycle, inspection, durable execution and optional integrations. Treat an unverified behavior as open. Keep existing public constructors and explicit registration available.

## Capabilities

### New Capabilities

- `agent-code-mode` — isolated, scoped tool programs with resource bounds and resumable execution.

### Modified Capabilities

- `agent-sdk` — direct attachment, shared tools, typed invocation and GTM migration.
- `agent-processors` — agent-local processing and guardrails across channels.
- `durable-agent-turns` — human decisions and typed tool suspension.
- `execution-event-cursors` — replayable agent output and live following.

## Impact

SDK, macros, application, core, runtime, provider adapters, storage, HTTP, sandbox adapters, GTM, tests and guides. Durable continuations and output need versioned storage. Only projects opting into code mode require an execution backend. Existing workspaces and agents gain no new privileges.
