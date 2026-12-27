# Proposal

## Why

Agent360 can review a virtual patch and render a bounded GTM report, but a developer cannot give an agent a reusable workspace with independent file backends, scoped tools and an optional command environment. A coding assistant needs to see which files its commands can actually reach and whether running them is safe for its deployment.

## What Changes

- Let a named workspace own its filesystem, virtual mounts, quotas and explicit tool choices. Start with an in-memory backend, a rooted local backend and a public extension contract. A filesystem can be used alone.
- Let a named Sandbox select an execution adapter. Ship a first-party `LocalSandbox` for trusted development commands, preserve the pinned container path for isolated jobs and support custom adapters. Treat execution visibility as a checked mapping, never an assumption about matching path strings.
- Bind consumers to selected names with narrower tools and permissions. Add independently selectable filesystem skills, scoped search, computer actions and language-server inspection. Refuse unsupported combinations before any effect.
- Expose capabilities, scope and restrictions through CLI, Studio, reviewed sources and run evidence. Port the optional report without expanding routine GTM or HR authority.
- Keep current authoring and historical records readable. No provider catalog, automatic dependency installation, host desktop access, managed worker deployment or implicit Git writeback.

## Capabilities

### New Capabilities

- `workspace-services` covers scoped indexing, search, language-server inspection and capability-specific desktop interaction.

### Modified Capabilities

- `agent-workspaces` gains named mount composition, safe resolution, scoped tools and reviewed mutations.
- `sandbox-execution` gains explicit backend selection, execution views, lifecycle and a trusted local provider.
- `skill-resources` gains bounded discovery and review of workspace-backed instructions.
- `studio-configuration` gains contextual inspection of workspace, Sandbox and effective use, including migration and runtime evidence.

## Impact

Build on `standardize-sdk-component-authoring` and its protected source graph. Touch SDK authoring, runtime grants and receipts, adapter contracts, storage, CLI, Studio and the GTM report during implementation. Keep portable definitions in Git and resolve physical paths, credentials and execution policy at deployment. Existing isolated-job guarantees continue to apply to any job requiring isolation. A trusted local process cannot satisfy them.
