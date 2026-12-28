## Context

Collection drafts cannot register SDK components. Linked projects disable configuration editing. Local author access and remote review grants are separate from catalog editing.

## Goals / Non-Goals

Deliver readable code for agents, registered workflow destinations and new call-agent flows. Keep arbitrary Rust edits, custom handlers, provisioning and release activation under developer control.

## Decisions

Use a constrained typed input rather than accepting file paths from the form. Generate ordinary modules, imports and explicit selections. Treat messages as channel and on-message declarations on agents. Use verified caller webhooks and UTC cron. Reuse the checkout journal for local review and the pinned provider review path for remote changes. Keep portable review available without granting source access. Build ownership data only with the trusted project tooling. Do not compile a connected repository in the writer.

## Risks / Trade-offs

Reject ambiguous source layouts. Existing application code can impose extra restrictions, so require a developer build and source check before declaring success. Keep the prior draft editor accessible. A stale base must be re-reviewed.

## Verification findings

- Provider-only alternatives cannot be a generated primary because the offline source build cannot bind them. Mark these profiles in the public SDK schema and omit them from the creation inventory on both sides.
- The Git transport must add new paths as regular files in the verified tree. Cover additions through an actual isolated Git round trip as well as the provider fixture.

## Acceptance evidence

The desktop and mobile captures below use the production Studio bundle with a synthetic admin server, the compiled GTM source manifest and an isolated development writer connected over a temporary socket. All files were written to disposable Git projects.

- [Agent editor](evidence/agent.png) and [workflow editor](evidence/workflow.png)
- [Mobile form](evidence/mobile.png) and [registration review](evidence/review.png)

The browser check opened Agents, reviewed the source, returned to the intact form, then created a scheduled workflow with an inline agent. Before confirmation Git was clean. After confirmation the five unstaged paths matched the project declaration, prompt, agent, trigger and workflow. Running the trusted source commands on this result registered the new agent, workflow, trigger and route. An unlinked editor could copy message and reply code without any write action.

A second offline SDK project built the generated agent with the double tool and returned 42 for a request to double 21. The provider tests used a simulated pull request service and a local Git round trip. No hosted pull request, release, live webhook, scheduled delivery or external model call was made.

## Trigger and step editor

Keep event configuration above the ordered step list. Pass each result to the next step. Schedule and webhook payloads start as JSON and default to text when no field is selected. Only the first step can select an event field. Messages start with text and end with a channel reply. Expose only pure, approval-free project steps with a verified String input and output. Use the SDK Call Agent binding for each placement. Manual approval uses the existing reviewer gate. Generated files stay in a single review. Source connector state for a different checkout must stay isolated, with no transfer of previous selections or approvals.

## Agent setup and workflow inspection

Use one Settings-first tab list for rendering and resolving links. Old agent chat links open the isolated Playground without carrying over a live conversation ID. Keep explicit one-off component tests separate. Playground submits published settings only, including retries. The main shell already names the agent and Playground. Inside, show a list of threads and a Slack-style conversation with author, time and a persistent composer. Remove the duplicate header, comparison controls, scenario shortcuts and configuration rail on every viewport. Keep existing comparison history readable and move diagnostic navigation to each reply. Use the configured model with explicit per-turn confirmation. The GTM example opts in to provider access for authenticated Studio testers only. Other hosts retain the default denial. Keep private test state, simulated tools and the exact request proof. Disable sending when inference is unavailable. Existing draft and comparison support belongs to the harness API, outside the Playground UI. On linked projects, the existing-agent editor can preview a channel list without expanding the creator's write permissions. The shared source generator validates selected surfaces against registered entries and emits one agent-owned message workflow. Credentials and app installation stay with the transport owner.

Build the graph and inspector from the same visible transitions. Draw a simple loop beside its decision only when the body has one unconditional edge back. Fall back to ELK for forks, joins and other complex shapes and use its bend points and label coordinates. Expose the optional execution limit only when both loop paths are visible.

## Verification scope for the updated editor

The earlier captures cover the original creation flow. They predate the step editor, surface selector, revised navigation and loop layout. The following checks need fresh results before archive.

| Task | Evidence to collect |
| --- | --- |
| 4.3 | In authenticated linked Studio, verify the expected checkout and creator branch. Confirm review leaves Git unchanged. Apply in a disposable checkout and inspect only the expected unstaged paths. |
| 5.3 | Build a generated workflow with multiple placements, review step order, check the generated source index and run writer coverage. Verify a second checkout uses a separate approval volume. |
| 8.4 | Inspect Daily Capacity in Studio, trace Repeat, Recheck and Done, focus a selected step and confirm Access opens. Inspect a branching definition and confirm its labels and paths remain separate. |
| 9.4 | Review Web and Slack together, confirm a single message workflow and reply, and build the generated SDK source. Check the agent's Surfaces and Playground views without dispatching a live Slack message. |

The browser checks in `apps/studio-web/tests/composition-browser.mjs` and `playground-browser.mjs` target disposable fixture ports. The writer checks in `registered-sources.mts` use the compiled project manifest. Include Studio type checking, tests, the production build and strict OpenSpec validation in the verification record.

## Private surface configuration

Use the same manifest renderer and bot identity validation as the Slack adapter. Recheck the agent, binding and operator on the harness for each request. Keep setup credentials out of the catalog and Git writer. Save a complete bundle for a declared installation only through the private Studio socket on opted-in local hosts, with a private directory and atomic replacement. Inspect the currently running connection separately from staged credentials. A matching harness restart activates stored credentials. The operator controls restarts, Slack installation and the host's ingress mode. Web uses the application's existing identity policy and endpoints. A readiness check never submits chat input.

Encrypt each complete Slack bundle using authenticated encryption and a key on a separate private harness volume. Bind the ciphertext to its slot. Reject unreadable keys and malformed or tampered files. Docker administrators who can read both volumes remain trusted.

A separate, explicit Slack agent test issues an expiring, random DM prompt scoped to the operator and installation. Sending the DM in Slack exercises normal ingress, member authorization, dispatch and reply delivery. Studio only watches its correlation status. Keep this observation in bounded process memory and never create a member link or post a message from Studio.

## Component runs, tests and evals

Filter authorized runs on the harness before pagination. Match the addressed agent or a recorded invocation by registration key. For workflow definitions, match the registered workflow ID. For a triggered workflow, match a root run to its persisted binding for that application and release, including the target agent and destination. Keep existing run inspection links and avoid exposing event inputs. Use descending creation time with run ID as a stable tie breaker.

Keep Settings first. Replace the one-off Test panel on agents and workflows with a Tests suite. Keep standalone step, tool and model testing. Store named eval rules separately from per-component input cases. Scope saved definitions to the viewer and project in this browser, keep actual outputs in memory, and warn users about saving sensitive examples. Require explicit execution, current permissions, a registered test target and confirmation before paid agent calls. Execute cases sequentially against the published generation and report assertion failures separately from execution errors. A binding tests the destination without firing the trigger or sending a message.

## Execution inspection

Read workflow topology from the recorded plan. Expose only step identifiers, transitions, decisions, status and attempt timing. Distinguish skipped branches, steps still pending, and failure paths. Reuse the graph canvas and keep execution inspection read-only. Capture each default agent loop iteration with its model, retry count, cache or replay source, authorized tool names, durations and outcome. Attach the records to the exact workflow step attempt or return them with a transient test. Never reconstruct a past run from the current definition or expose prompts, model reasoning, credentials, raw errors or tool payloads. Explain unavailable historical data.

## Workflow START and END

Provide the SDK prebuilt steps `builtins::START` and `builtins::END` in the Steps library. Place them at the outer edges of generated typed chains. The SDK supplies their identities, labels and connections for every workflow. Existing chains retain their behavior. Derive one pair of boundary markers from each SDK graph and from its pinned plan without changing the serialized plan, adding runnable nodes or consuming the step budget. Follow the outer workflow through joins. Restrict edges to visible nodes. Put the selected trigger before `START`, preserve step identity and separate the selected successful exit from other terminal steps. Record the first transition into execution and the terminal timestamp on the checkpoint. Keep the start across resumes, clear stale finish times on retry and leave missing historical timestamps unknown. A stopped run can have a finish time without reaching the success path.

All GTM workflow modules use explicit SDK boundaries. For Lead Intake and Discount Review, `conditional_paths` prepares both terminal branches and `.end(builtins::END)` builds the graph. The existing `conditional` method delegates to the same builder. Neither form adds a join or changes the saved executable plan.

## Selling Agent360

Use the GTM bot's existing Web and Slack thread, identity and configured model. Give the model an explicit product brief and a typed, side-effect-free pilot planner. The planner maps engineering constraints to a recommended evaluation, a reproducible failure case and an observable success criterion. The model owns discovery and follow-up prose. It may decline a poor fit. Keep demo calculator operations out of the sales model's tool list, reject any attempted use and keep the offline fixture and explicit demo workflows available separately.

Verify the deployed path with a synthetic Web thread via the GTM endpoint. Check the runtime tool exchange and successful upstream provider spans separately from model loop records. A chat check must never send Slack DMs, create real accounts or contact prospects.

## Final development checks

- The authenticated Compose UI reached Rust review for an agent with Web and Slack and a scheduled workflow with reordered steps. The live checkout remained unchanged. The compiled GTM writer integration applied reviewed changes in disposable repositories and rejected stale, unauthorized and replayed requests.
- In the deployed Daily Capacity graph the seven nodes had disjoint bounds. Selecting START, END and Days Remaining updated the inspector. Focus and node clicks worked. Both the agent and trigger binding exposed Runs with filters and automated Tests.
- Web setup and Socket Mode manifest preview used the running harness. Malformed synthetic credentials were rejected without reflection or a save option. Isolated tests covered private storage, tamper rejection and redaction. No real credential was replaced in these checks.
- The Studio production build, TypeScript check and 117 Bun tests passed with the SDK CLI and source fixture. The live Playground check used an explicitly confirmed model request with private history and simulated tools. The separate GTM smoke test exercised discovery, pilot planning and a follow-up against the configured provider.
- Verify with `cargo fmt --all -- --check`, locked workspace Clippy and tests, `cargo test --locked -p agent360-gtm-agents review_compiled_sources_in_studio -- --ignored` and `openspec validate studio-rust-creation --strict --no-interactive`. Integration tests requiring other external services remain opt-in.
