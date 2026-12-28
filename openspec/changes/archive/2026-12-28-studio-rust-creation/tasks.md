## 1. Source generation
- [x] 1.1 Generate and compile typed agent, message, webhook and schedule source including new and existing destinations.

## 2. Review
- [x] 2.1 Add scoped local review and conflict-safe apply with coverage for denial and stale bases.
- [x] 2.2 Support remote creation reviews against verified source with explicit confirmation and tests.

## 3. Studio
- [x] 3.1 Wire both collection entry points, inline creation, review, recovery and developer handoff.
- [x] 3.2 Exercise the UI and SDK paths, document setup and run verification.

## 4. Linked development stack
- [x] 4.1 Add a branch-bound creator role, enforce its limits and cover both successful creation and denied edits.
- [x] 4.2 Expose the workflow action on both collection pages and document how to start the linked stack.
- [x] 4.3 Verify the real Compose deployment through authenticated Studio and exercise local application in a disposable checkout.

## 5. Workflow steps
- [x] 5.1 Add ordered, validated typed steps, reusable project step discovery and unique agent placements.
- [x] 5.2 Let authors define a trigger first and configure, add, move and remove steps with a live execution preview.
- [x] 5.3 Verify multi-step Rust builds, writer review, browser behavior and the running stack. Allow a separate connector volume for a new checkout without resetting prior approvals.

## 6. Agent navigation
- [x] 6.1 Show Agents and Tools tabs on the Agents page, preserve direct links and maintain context on tool details.
- [x] 6.2 Update navigation coverage and documentation, including the distinction between browsing tools and assigning them to an agent.

## 7. Consistent collection navigation
- [x] 7.1 Open Triggered Workflows first from the sidebar, retain the other tabs and preserve all direct links.
- [x] 7.2 Align collection tabs, headings and controls, distinguish local drafts and keep runtime schedules accessible.
- [x] 7.3 Update navigation coverage and Studio guidance and review the file changes.

## 8. Readable workflow graphs
- [x] 8.1 Separate loop, return and exit paths and preserve routed branches and meaningful labels in definitions and triggered workflows.
- [x] 8.2 Clarify step inspection and trigger timing, and hide empty workspace notices on the graph.
- [x] 8.3 Add regression coverage for loop layout, branching and restricted graphs and review the source changes.
- [x] 8.4 Verify graph rendering and interactions in a running Studio build.

## 9. Agent surfaces
- [x] 9.1 Select registered surfaces independently on new agents and user-message workflows. Validate the selection and generate one Rust message handler with an explicit reply.
- [x] 9.2 Show per-agent Surfaces, distinguish active and eligible attachments, and support source review while preserving the branch's restricted writer.
- [x] 9.3 Cover multiple surfaces, validation, internal-only agents and review behavior. Update the developer guide.
- [x] 9.4 Verify the Studio flow and SDK build in a running development environment.

## 10. Agent Playground
- [x] 10.1 Remove the Live chat view and use the isolated Playground for agent conversation links, including old bookmarks.
- [x] 10.2 Update browser coverage and docs while retaining published API and transport permissions.

## 11. Consistent component details
- [x] 11.1 Put Settings first, group configuration ahead of testing and keep shared tabs in the same order and style. Restore Access on triggered workflows.
- [x] 11.2 Make agent settings actionable with direct links to permitted configuration areas, and preserve draft, review and access boundaries.
- [x] 11.3 Update navigation coverage and guidance.

## 12. Set up surfaces in Studio
- [x] 12.1 Expose authorized per-agent Web and Slack diagnostics, manifest preview, and side-effect-free connection checks.
- [x] 12.2 Allow trusted private Studio operators to verify and stage complete Slack credentials server-side, with restart semantics, no secret readback and isolation by project and agent.
- [x] 12.3 Add guided setup, copyable manifests and Web endpoints, credential status, connection results and recovery guidance under Surfaces.
- [x] 12.4 Add coverage for grants, redaction, storage, transport selection and setup UI. Document activation and testing.
- [x] 12.5 Verify the rebuilt Studio and harness together with controlled test credentials.
- [x] 12.6 Encrypt saved Slack credentials with an independent private key and verify tamper rejection.
- [x] 12.7 Let operators open a live Slack agent check, send a unique DM from Slack, and follow ingress and confirmed reply status without exposing other conversations.
- [x] 12.8 Recognize Slack-formatted test prompts, distinguish no verified event from a blocked member or failed admission, and cover retry behavior and recovery steps.
- [x] 12.9 Add three project skills under `.agents/skills` with bounded read-only Victoria queries. Cross-check a Slack incident across all three stores.

## 13. Component runs, automated tests and reusable evals
- [x] 13.1 Filter authorized run history by agent, workflow and exact trigger binding before pagination.
- [x] 13.2 Add paginated Runs with filters and trace links, and replace singular Test with automated Tests for agents and workflows.
- [x] 13.3 Support separate creation and reuse of scoped evals and saved cases, automatic assertions and authorized suite execution.
- [x] 13.4 Add regression coverage and Studio guidance for run filtering, navigation and test execution.
- [x] 13.5 Verify the harness and Studio changes, run the focused suites and validate OpenSpec before archive.
- [x] 13.6 Show the full recorded workflow graph, step decisions, attempts and timing in Runs and Tests.
- [x] 13.7 Record and display agent loop iterations for tests and run attempts, with content-free tool outcomes and honest historical gaps.

## 14. SDK workflow boundaries
- [x] 14.1 Register SDK prebuilt START and END steps, expose them in the Steps library and use them in generated Rust and compiled graphs without changing executable plans.
- [x] 14.2 Record start and finish times across queued, resumed and terminal runs and project visible graph boundaries.
- [x] 14.3 Show distinct, inspectable START and END steps and the recorded path on definition, binding, run and test graphs.
- [x] 14.4 Cover boundary behavior with SDK, runtime and Studio tests and document authoring and inspection.
- [x] 14.5 Verify SDK compilation, runtime tests, Studio rendering and strict OpenSpec validation before archive.
- [x] 14.6 Use explicit START and END in all nine GTM workflow definitions, support a shared END after conditional paths and cover the migration with regression tests.

## 15. Agent360 sales conversations
- [x] 15.1 Give the live GTM agent an Agent360 product brief, discovery and objection handling, and separate sales from the seat pricing demo.
- [x] 15.2 Register a typed pilot planning tool with measurable acceptance criteria and a path for unknown or incompatible Rust requirements.
- [x] 15.3 Exercise the sales policy, update the GTM guide and bindings, and add a reproducible live chat check.
- [x] 15.4 Verify the running model and tool path with a synthetic conversation, check the deployed health and validate the change.

## 16. Chat-only agent Playground
- [x] 16.1 Remove the duplicate heading, version controls, scenario shortcuts and instructions and model rail, including mobile controls.
- [x] 16.2 Present private threads and a single chronological transcript with a persistent composer, published-only submissions and retries, cancellation and reply evidence.
- [x] 16.3 Cover navigation, input, thread lifecycle and narrow screens, update guidance and validate the Studio build.
- [x] 16.4 Opt the GTM example into confirmed model inference for authenticated Studio tests, retain simulated actions and verify the deployed path.
