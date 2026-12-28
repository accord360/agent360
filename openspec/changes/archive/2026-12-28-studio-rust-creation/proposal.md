## Why

An inactive collection draft cannot be built or reviewed in Git. Developers need the Rust definitions and wiring together so Studio-created agents and triggered workflows can enter normal project review.

## What Changes

- Give agents and triggered workflows dedicated creation forms with model, tool, trigger configuration, ordered workflow steps, reusable destinations and inline component selection.
- Preview a deterministic SDK change and support explicit handoff to the project for review. Keep browser drafts separate from compiled resources.
- Guard writes using existing checkout or provider authority, revalidate the base and explain rebuild and verification.
- Select registered surfaces when creating an agent, review existing surface choices, and use Playground for private, chat-only conversations. Keep model and instruction changes in the agent editor.
- Set up Slack in Studio with a manifest, encrypted credentials, a bot check and a live DM check. Show Web endpoints and readiness.
- Add project-local VictoriaTraces, VictoriaLogs and VictoriaMetrics skills for diagnosing the agent and its transport on the existing private telemetry network.
- Make Settings the consistent starting point and keep workflow loops, exits and labeled branches readable.
- Give agents, workflow definitions and triggered workflows Runs and automated Tests. Retire their singular Test tab. Create reusable evals separately in Studio.
- Show the recorded workflow path with step details and inspect each agent loop iteration in both Runs and Tests.
- Expose prebuilt SDK `START` and `END` steps, use them in generated Rust and Studio graphs, and show recorded execution times.

- Make the live GTM example sell Agent360 to engineering teams through discovery, technical fit assessment, scoped pilots, objection handling and draft follow-ups.

## Capabilities

### New Capabilities

- `studio-rust-creation` covers form-to-source generation, review and delivery for typed SDK projects.

### Modified Capabilities

- `lead-qualification` distinguishes Agent360 sales discovery from the example seat calculator.

- `studio-configuration` moves the shared Tools library from the sidebar into Agents while keeping tool URLs and per-agent assignments intact. Triggered Workflows becomes the default workflow view. Both libraries share a consistent heading, tab row and toolbar. Details group configuration before testing. Workflow graphs preserve the routing of visible transitions.
- `studio-agent-playground` uses one isolated Playground entry for conversations, including legacy chat bookmarks.

## Impact

Studio collections, the development writer, source review, SDK fixtures, private harness storage, Slack delivery diagnostics and developer documentation. No automatic publication or runtime registration.
