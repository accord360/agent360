# Design

## Context

`packages/application/src/registry.rs` offers sorted, scoped descriptors of agents, workflows, executors and tool contracts. `packages/sdk/src/project/registry.rs` also records resources, sources and references. `packages/application/src/function_authoring.rs` already derives handler metadata. No single read model distinguishes a function, two aliases and their invocations. See `application-registry`, `sdk-component-sources` and `component-authoring` for guarantees to preserve.

## Goals / Non-Goals

**Goals** — One validated application graph shared by all consumers. Use one portable definition model in local and managed runtimes.

**Non-goals** — No process-global registration, implicit network discovery, new execution engine or bundled grants. Invocation rules land in change 2.

## Decisions

### Use explicit handles

Propose `Function<I, O>`, `DefinitionRef` and `UseRef` in the SDK. `Project::builder` collects exports with explicit IDs and mapped sources. Derive schemas from Rust types, preserve declared metadata and require stable versions. Macros are optional and emit the same descriptors. Function logic remains directly callable. A global inventory would make two projects in one process leak entries to each other.

### Author a project extension

Expose public typed builders and adapter traits through the SDK. Proposed Rust surface for an application-owned integration:

```rust
let knowledge = ConnectedApp::builder("company-knowledge")
    .adapter(CompanyKnowledge::new())
    .operation::<Search, Hits>("lookup", ["documents.read"])
    .build()?;
let search = McpServerDefinition::builder("company-search")
    .endpoint_ref("company-search-origin")
    .tool::<Search, Hits>("find")
    .requires_app("find", knowledge.reference(), ["documents.read"])
    .build()?;
let project = Project::builder("acme", project_source!("project.rs"))
    .connected_app(knowledge, project_source!("apps/knowledge.rs"))
    .mcp_server(search, project_source!("servers/search.rs"))
    .build()?;
```

The typed adapter owns new integration behavior, input and result codecs, resource enforcement and capability checks through a trusted host boundary. A declarative definition can instead reference an already installed adapter for labels, schemas, endpoint references, scopes, server operations and app requirements. Config cannot supply executable handlers. Validate the adapter's supported operations, scopes, resource constraints and authorization requirements. Reject unavailable adapters and invalid declarations without consulting a provider-name whitelist. Keep host origin and network policy enforcement. Registering a developer-operated or external server only describes an endpoint. Its deployment and lifecycle stay outside registration.

Build the example as an external fixture depending only on public SDK exports. Test declaration and lookup in change 1, optional library equivalents in 3, persistence and MCP edges in 4, actual scoped connections in 5–6 and Studio discovery and review in 7.

### Use three identities

A definition key is scoped by application and kind, stable local name and immutable revision. Keep existing shared executable name rules. Connected Apps are extensible service definitions independent of saved accounts. MCP servers have their own identity and authentication requirements. MCP tools include their server key. Use keys contain the owner, a stable local placement ID, role and binding revision referencing the target version. Names, source lines and array positions are unsuitable identities. Record root and parent run, invocation ID, binding revision, release pin and attempt separately. Retries share a logical effect key. A loop creates a fresh occurrence per iteration. Record whether an operation uses a personal, approved shared or designated system connection independently of the run subject. Keep optional adapter method metadata separate. None of these fields imply that a credential grants the caller permission. Expose only safe labels on authorized views.

### Validate then project

Compile and validate in a temporary graph before exposing any entry. Use the existing project catalog and component edges for immutable revision membership and a reverse index. Project the same graph into scoped SDK queries, CLI JSON and paginated private admin reads. Enforce visibility before filtering and counting. Separate source permission from discovery and never return code, credentials or instructions from a list. Resolve historic keys against the pinned release. Preserve unknown legacy provenance.

### Reusable trigger presets

Expose project.agent(name), project.workflow(name), project.tool(name) and project.mcp_server(name) plus plural collection methods. Preserve existing application accessors and use typed project-scoped references for checked bindings. Keep internal snapshots for authorized contextual discovery. Functions, steps, skills, Connected Apps and qualified operations belong in relevant owner APIs and settings. Expose message presets only in channel and event wiring. Retain individual step and route identities only on usage edges and in authorized diagnostics. A keyed lookup never promotes a placement. Respect visibility on both endpoints and the route itself.

## Risks / Trade-offs

- Identity collision across old and new registrations → map known identities explicitly and reject conflicts with a repair location.
- Large usage graphs → bound traversal, page with a scope and version bound cursor, and invalidate outdated cursors.

## Migration Plan

Ship additive descriptors and read endpoints first. Adapt existing registrations and compare both catalogs on the GTM and starter fixtures. Older clients keep their existing views. Roll back readers without deleting retained versions or inventing new keys for active work.

## Delivery order and ownership

This is one review series. Each proposal has its own examples, migrations and acceptance tests. Read the [project API proposal](proposal.md) first. Names in the designs illustrate proposed Rust interfaces.

| Order | Change | Depends on | Outcome |
| --- | --- | --- | --- |
| 1 | [Definitions](proposal.md) | Existing scoped registry and typed projects | Declare something once and find every authorized use. |
| 2 | [Bindings](../2026-12-26-compose-callable-bindings/proposal.md) | 1 | Give it different roles and contracts. Run a single qualification workflow from GTM and intake. |
| 3 | [Built-ins](../2026-12-26-package-sdk-builtins/proposal.md) | 1–2 | Select portable presets, Connected Apps and MCP server definitions explicitly. |
| 4 | [Skills, MCP and dependencies](../2026-12-26-declare-skill-and-mcp-access/proposal.md) | 1–2, includes fixtures from 3 | Inspect the full set of service requirements at each trigger. |
| 5 | [Execution identity](../2026-12-26-pin-trigger-execution-identity/proposal.md) | 2 and 4 | Persist connection configuration and grants. Pin one subject and resolve personal, operation-specific shared or system access without fallback. |
| 6 | [Connect and resume](../2026-12-26-resume-user-service-connections/proposal.md) | 5 | Let the verified user grant missing access and resume safely. |
| 7 | [Studio](../2026-12-26-organize-studio-composition/proposal.md) | 1–6 and the Playground navigation change | Compose, inspect and review from the same contracts in Studio. |

Steps 3 and 4 can develop in parallel against the interface from 2. Until 5 and 6 are active, unresolved service-bound uses fail closed. Existing workflows retain their behavior where a verified identity is provable. Change 5 blocks ambiguous admissions even for routes without service declarations. Never turn a planned integration on by installing a package.

## Composition comparison

Reviewed 26 December 2026 against the linked official guides, Mastra core 1.91.0 declarations in the disposable Studio fixture and Agent360 at `e72b9c4`. This is a capability comparison. It does not certify provider coverage, equivalent implementation details or version compatibility. The Playground is included in the merged baseline.

| User task | Mastra evidence | Agent360 today | Proposed outcome and deliberate differences |
| --- | --- | --- | --- |
| Register and look up reusable definitions | [Mastra class and lookups](https://mastra.ai/reference/core/mastra-class) | `packages/application/src/registry.rs` exposes a scoped descriptor projection. `packages/sdk/src/project/registry.rs` knows about many more project resources. | 1 adds independent functions, skill, Connected App and MCP identities, reverse usage and distinct execution records. Discovery confers no authority. |
| Turn an agent or workflow into an agent tool | [Agent tools](https://mastra.ai/docs/agents/using-tools) | `packages/sdk/src/builder.rs` accepts tools. `packages/application/src/delegation.rs` covers limited handoff. GTM attaches a registered function tool. | 2 makes both targets explicit, typed and reusable. An alias is local to a particular binding. A specialist can return a value without transferring ownership. |
| Use agents, tools and workflows as steps | [Agents and tools](https://mastra.ai/docs/workflows/agents-and-tools), [Step](https://mastra.ai/reference/workflows/step), [Workflows](https://mastra.ai/docs/workflows/overview) | `packages/core/src/platform.rs` already has component calls and `packages/sdk/src/sequence.rs` composes steps. | 2 adds a common role model, including reuse of step logic as a tool. Graph transitions and approval state stay with the original placement. |
| Adapt inputs and get structured answers | [Input mapping](https://mastra.ai/docs/workflows/control-flow), [Structured output](https://mastra.ai/docs/agents/structured-output) | `packages/application/src/agent_schema.rs` and typed handlers cover configured contracts. | 2 keeps fixed function and workflow schemas and locks an agent call contract per binding. Runtime input cannot modify that contract. |
| Select useful presets and resources | [Tools](https://mastra.ai/docs/agents/using-tools), [Skills](https://mastra.ai/docs/workspace/skills), [MCP](https://mastra.ai/docs/mcp/overview) | Messaging helpers, sandbox grants and a narrow host-supplied MCP interface exist. A complete opt-in composition catalog is missing. | 3–4 add curated Rust constructors, pinned resources and transitive access manifests. The requested preset list is an Agent360 choice. |
| Connect the right person and continue | [MCP authorization](https://mastra.ai/docs/mcp/overview), [Suspend and resume](https://mastra.ai/docs/workflows/suspend-and-resume) | Surface links and revocable adapter leases exist. `TriggeredWorkflow` currently carries routing and translation, without the requested connection policy. | 5–6 add one immutable effective subject and origin-bound recovery. No assumption that Mastra implements this exact identity policy. |
| Navigate and diagnose | [Studio](https://mastra.ai/docs/studio/overview) | The merged `build-studio-agent-playground` provides contextual testing with an Advanced inventory. | 7 separates reusable discovery, per-use configuration and Project Settings while preserving isolated tests, Git review and existing bookmarks. |

The local SDK check looked at Mastra's `dist/mastra/index.d.ts` lookup signatures and `dist/workflows` step overloads. The JavaScript APIs inform ergonomics only. No TypeScript runtime, Mastra dependency, new framework dependency or hosted-only agent definition is proposed.

## End-to-end acceptance map

Numbers refer to the delivery order above. Each check ties an observable result to its owning tasks. Reuse the same synthetic project across the Rust SDK, CLI and Studio. Use deterministic provider responses, simulated transports, a local authorization fixture and no live messages.

| Scenario | Owning tasks | Evidence to collect |
| --- | --- | --- |
| Register once, discover everywhere | [1](tasks.md) 1.1–2.3, [7](../2026-12-26-organize-studio-composition/tasks.md) 1.1–1.2 | Distinct definition, use and invocation keys in scoped results. One named definition, its permitted placements and no hidden counts in Studio. |
| Reuse the GTM qualification workflow | [2](../2026-12-26-compose-callable-bindings/tasks.md) 1.1–3.2, 7 §2 | GTM tool and intake step resolve one version. Each performs one evaluation. Verify typed boundaries and follow-up evidence. Repeat the role matrix for functions and agents with different call formats. |
| Assemble a digest from optional presets | [3](../2026-12-26-package-sdk-builtins/tasks.md) 1.1–2.3, 2 §2 | Import creates zero entries. Explicit selection gives summary and schema extraction agents, tools, steps, typed functions and workflows. Test origin reply, group notification, recall and confined files with ordinary denials. |
| Explain direct and indirect access | [4](../2026-12-26-declare-skill-and-mcp-access/tasks.md) 1.1–2.3, 7 §2 | Trigger → workflow → agent → skill → MCP server (its own authentication plus Drive) → tool (Calendar and Sheets). Show four independent requirements, per-path scopes and blockers before invoking anything. |
| One workflow, different triggers | [5](../2026-12-26-pin-trigger-execution-identity/tasks.md) 1.1–3.3, [6](../2026-12-26-resume-user-service-connections/tasks.md) 1.1–3.3 | A Slack or web run retains the initiating user. Connect personal services privately and resume once. A scheduled digest uses only designated system grants regardless of subscribers. Test SDK, API, restart and approval boundaries. |
| Separate identity and account selection | 4 §2, 5 §2, 6 §1, 7 §2 | System root A → nested B → descendants inheriting B or choosing A. Siblings keep A. Server and app choices vary independently. Revoke B, verify exact affected paths and no fallback. Reject arbitrary account switches in User and all user credentials in System. |
| Personal Calendar and shared knowledge | 1 §2, 2 §2, 3 §2, 4 §2, 5 §§1–3, 6 §§1–3, 7 §2 | One verified user reads personal Calendar and searches approved company documents through a single reviewed service binding. Deny out-of-scope data even when the service can read it. Check sibling, child, copied preset and MCP isolation. Remove Calendar access, Connect at origin and resume once. Revoke shared access during the wait and verify no substitute, no repeated effects and redacted audit provenance. |
| Separate registrations, setup and usable access | [4](../2026-12-26-declare-skill-and-mcp-access/design.md#persist-registrations-and-requirement-edges) §1, [5](../2026-12-26-pin-trigger-execution-identity/design.md#relational-connection-model) §1, 6 §1, 7 §2 | Inspect the seven-table model. Two servers share an app, one server needs several apps. One Salesforce setup supports two users. Each system setup has at most one connection. Race provisioning, rotate, change scopes and upgrade populated SQLite and PostgreSQL stores twice. Registration and setup alone supply no grant. |
| Register a custom integration alongside SDK examples | 1 §1, 3 §1, 4 §§1–2, 5 §§1–2, 6 §1, 7 §2 | Build Company Knowledge and Company Search in an external SDK-only fixture. Opt into Calendar and Scheduling separately. Verify discovery, scoped persistence, setup, missing access, authorized lookup, revocation and unchanged Studio. Use local fakes. No server provisioning, provider whitelist or real accounts. |
| Complete tasks in Studio | [7](../2026-12-26-organize-studio-composition/tasks.md) 1.1–3.2 | Record accessible side-by-side walkthroughs, where-used links, permission reasons and effective selections. Verify legacy navigation, Git review, diagnostic discovery, safe Playground and live consent. |

## Follow-ups beyond these changes

Track visual workflow execution and isolated tool laboratories, deeper MCP transport and processor management, workspace and sandbox management, datasets, scorers, experiments, monitoring, and expanded review and release UX separately. These proposals preserve the existing runtime, test and release paths. Their coverage does not certify broad Mastra parity or ship live connectors for every named app.

Borrow live components from the owning project or application. Preserve provider, graph, handler and server dispatch behind the typed API. Discovery exposes safe projections only. Tools and reusable step bodies can be selected as either role. Graph transitions remain local. Reject foreign handles even if a second project has the same name for a component.
