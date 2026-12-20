# Tasks

## 1. Public API baseline and Rust compatibility

- [ ] 1.1 Inventory crate exports, macros, settings, route contracts, command syntax, auth boundaries and consumers. Record primary and total counts, setup steps and required types for five representative journeys. Capture legacy HTTP, SSE, terminal and SDK fixtures.


- [ ] 1.2 Add downstream compile fixtures for existing constructors, macros, explicit registration and recorded invocation. Define the prelude export list and check crate dependency direction.
- [ ] 1.3 Implement the curated prelude and model handle with explicit and environment-based configuration for four providers, a local fixture and custom providers. Test missing credentials and redaction.
- [ ] 1.4 Implement AgentBuilder with instructions, model settings, tools, bounded calls and policy defaults. Test invalid and duplicate configurations.

## 2. Execution and tools

- [ ] 2.1 Support named tool parameters, plain and fallible returns and explicit attachment. Test schemas, compile failures, invalid arguments and legacy request structs.
- [ ] 2.2 Implement async prompt execution on the existing loop with blocking isolation. Test single-thread runtime responsiveness, cancellation, deadlines, call limits and stateless repeat prompts.

## 3. Memory and hosting

- [ ] 3.1 Expose independent short-term and long-term agent settings. Test disabled defaults, bounded history, tool-pair integrity, retention, retrieval and explicit writes.
- [ ] 3.2 Add independent local chats and persistent sessions scoped by verified caller, conversation and agent. Test restart, caller isolation and missing backend errors.
- [ ] 3.3 Implement ApplicationBuilder using existing registration, validation and launch behavior. Test agent reuse, channel permissions, invalid references and workflow-only hosts.

## 4. Workflows, storage and integrations

- [ ] 4.1 Add a typed workflow declaration for steps, branches, joins, bounded loops, delegation and approvals. Verify invalid topology and checkpoint compatibility.
- [ ] 4.2 Provide consistent run handles for inspection, event history, approval, cancellation, child listing and retry. Verify permissions, deadlines and replay after restart.
- [ ] 4.3 Simplify configuration for in-memory, SQLite and PostgreSQL stores, migrations and memory backends. Verify separation of storage capabilities and documented precedence.
- [ ] 4.4 Configure channels, signed callbacks, triggers, cron, notifications and webhooks through the application. Test identity, deduplication, failure reconciliation and bounded fan-out.
- [ ] 4.5 Consolidate startup validation, safe errors, progress, metrics and tracing. Document stable error categories and verify redaction.

## 5. HTTP and CLI

- [ ] 5.1 Add authenticated content-only chat and scoped correlation IDs. Test continuation, partial-ID rejection, explicit-ID retries, conflicts and legacy payloads.
- [ ] 5.2 Verify existing health, metrics, chat, SSE, Slack manifest and callbacks, webhook and run routes against captured fixtures. Cover ownership and operator restrictions.
- [ ] 5.3 Implement grouped commands and help for discovery, prompts, chat, workflows and run controls. Preserve legacy forms, denial paths, pagination and terminal behavior.
- [ ] 5.4 Add CLI JSON mode with separate diagnostics. Test parseable output, exit codes, invalid inputs and redaction.
- [ ] 5.5 Compare equivalent SDK, HTTP and CLI operations on a shared fixture store. Check identifiers, error mapping, lifecycle and cancellation. Verify Studio and automation compatibility without widening authorization.

## 6. Examples and developer documentation

- [ ] 6.1 Migrate Echo Agent and its README. Compile and run the offline quickstart and compare the existing CLI demo snapshot and events.
- [ ] 6.2 Migrate GTM Agents and its README. Preserve fixture and Gemini modes, grounded qualification, GTM and HR access policies, approvals, Slack threads and notification routes. Verify offline CLI and authenticated HTTP examples, including response IDs, inspection and retries.
- [ ] 6.3 Migrate Workflow Lab host and workflow declarations and its README. Exercise the existing graph, SQLite restart, approval, inspection and digest tests.
- [ ] 6.4 Update the examples index, root README and authoring, application and provider guides. Convert examples.md sketches into tested Rust examples and publish the compatibility mapping.
- [ ] 6.5 Test the documented shell, HTTP and JSON examples against running local fixtures. Confirm required environment variables, startup, output and cleanup instructions for each binary.

## 7. Acceptance

- [ ] 7.1 Publish the before/after inventory with primary API reductions, retained advanced APIs, migration links, measured setup steps and any future deprecation candidates. Confirm no undocumented removals.


- [ ] 7.2 Run formatting, locked workspace check, strict Clippy, locked workspace tests and all three offline demos. Record results and skipped integrations.
- [ ] 7.3 Validate the change and all OpenSpec artifacts in strict mode and confirm the documented quickstart uses only public SDK entry points.
