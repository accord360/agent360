# Agent360 — Product Design

Version: 0.1 · November 28, 2026 · Status: proposed product baseline

## 1. Product definition

Agent360 is a Rust-first platform for developers to build, run, inspect and deploy stateful agents and workflows. It combines a code-first SDK, an Agent360-owned agent execution, durable execution, integrations and a native GPUI developer workbench.

The same application must run locally, on customer-operated infrastructure and on Agent360-managed infrastructure. Managed offerings operate the core in production and add organizational operations; they must not require developers to rewrite agents.

Interpretation of the deployment requirement: support self-hosting and an Agent360-hosted managed service. Also define a managed customer-cloud option as an enterprise deployment, with delivery phased separately. “Hosted” identifies where a system runs; “managed” identifies who operates it.

### Confirmed direction

- Rust SDK, agent execution and runtime, with no dependency on Rig or LangChain/LangGraph.
- GPUI for the desktop Studio application.
- Developers author capabilities in code and keep source in Git.
- Full coverage of Mastra's capability areas is the product scope baseline, delivered progressively.
- Agent360 owns public contracts, execution state, events and persistence formats.
- Pluggable providers, storage, channels, identity, sandboxes and execution infrastructure.

### Product promise

Build once, inspect locally, deploy to an environment you choose, and retain visibility and control over every execution.

## 2. Users and jobs

| User | Primary job | Product experience |
|---|---|---|
| Application developer | Implement agents, tools and workflows | Rust SDK, CLI, examples and GPUI Studio |
| Platform engineer | Operate deployments and integrations | Deployment controls, worker operations, connection configuration and diagnostics |
| Team administrator | Govern access, spend and data | Organizations, roles, policies, budgets and audit records |
| Reviewer/operator | Inspect failures and approve work | Run inspector, approval inbox and recovery controls |
| End user | Complete a task through an agent | Slack, embedded product UI or another configured channel |

Agent360 is developer-first. Studio complements code; it does not require a visual workflow builder. End users do not need to understand runtime concepts to use an agent.

## 3. Product offerings and responsibility

Names below are working product labels, not final commercial packaging.

| Offering | Execution location | Operator | State and credentials | Primary use |
|---|---|---|---|---|
| Local development | Developer machine | Developer | Local stores and development secrets | Build, debug and evaluate |
| Self-hosted | Customer infrastructure | Customer | Customer-owned stores and secret systems | Independent production operation |
| Agent360 Cloud | Agent360 infrastructure | Agent360 | Tenant-isolated managed services | Fast deployment with managed operations |
| Managed customer cloud | Customer cloud account/network | Shared, under an explicit operations agreement | Customer-controlled data services and credentials | Enterprise networking and data requirements |

The core self-hosted runtime must operate without an Agent360 account, cloud dependency or mandatory telemetry. Agent360 Cloud uses the same core and adds a control plane for organizations, builds, releases, fleet operations, quotas, billing and managed infrastructure.

Managed customer cloud uses an outbound authenticated worker connection where feasible. It exchanges a documented minimum of operational metadata with the control plane. Prompts, tool outputs, secrets and files stay in the customer data plane by default; any export is explicit. The exact metadata contract and disconnection behavior must be agreed before this offering ships.

### Packaging principles

- Keep agent definitions, workflow execution, persistence, approvals, local inspection and extension interfaces available to self-hosted deployments.
- Monetize hosted operation, collaboration and enterprise management; choose exact feature packaging separately.
- Bring-your-own model credentials is the initial model-access approach. A billed model gateway is a later option.
- Proposed licensing direction: a permissively licensed core. License selection and component boundaries remain a decision, not an established commitment.
- A customer must be able to export project configuration and documented data formats. Cross-deployment run migration requires version compatibility and separate credential provisioning.

## 4. Product architecture

```mermaid
flowchart TD
    D["Rust projects and Git"] --> B["Build and release"]
    B --> R["Agent360 runtime deployment"]
    S["GPUI Studio and CLI"] --> A["Authenticated runtime API"]
    C["Slack and other channels"] --> A
    A --> R
    R --> W["Execution workers"]
    W --> P["Models, tools and sandboxes"]
    W --> T["Persistent state and events"]
    M["Managed control plane"] -.-> B
    M -.-> R
```

### AgentLoop, runtime and control plane

The agent execution prepares context, calls a model, validates proposed actions, executes approved tools and determines when to continue or stop. It supports an agent loop within an execution run.

The runtime owns durable lifecycle, scheduling, concurrency, storage, recovery and coordination across agent and workflow runs. A lightweight local mode can host the API and worker in one process; production can separate them.

The managed control plane owns organizations, environment provisioning, build orchestration, release promotion, deployment status, usage accounting and fleet operations. It does not sit in the critical path of every model or tool call.

Studio runs as a separate desktop application. Closing it must not stop a server-side run. Studio connects to local, self-hosted or managed environments through the same versioned API. UI updates consume execution events; they do not directly modify database state.

## 5. Capability scope

This is the Agent360 capability map. It represents intended scope, not implemented functionality or a promise that every item ships in the initial release.

| Component | Agent360 responsibility | Studio experience |
|---|---|---|
| Models | Provider adapters, streaming, capability discovery, structured output, embeddings, multimodal content, routing and fallback | Model configuration and raw request inspection |
| Agents | Instructions, tools, context policy, model configuration and output contracts | Chat and configuration inspection |
| Tools | Typed schemas, validated invocation, permissions, cancellation and execution metadata | Tool explorer and invocation inspector |
| AgentLoop | Iteration, stopping rules, budgets, middleware/processors and guardrails | Step timeline and termination reason |
| Multi-agent | Delegation, routing, handoffs, isolated context and child runs | Parent/child execution tree |
| Workflows | Typed steps, branching, parallelism, loops, state, dynamic work, snapshots and resume | Workflow graph and step details |
| Background work | Durable agents, tasks, goals, schedules and trigger history | Task and schedule views |
| Memory | History, working memory, recall, observation-based compression and multi-user threads | History and memory inspection |
| Knowledge | Loading, parsing, chunking, indexing, retrieval, scope enforcement and pinned context | Sources, ingestion status and retrieval inspection |
| Skills | Instruction/resource packages, discovery, activation and versioning | Skills and activation history |
| Workspaces | Filesystem capabilities, search and artifact handling | File and artifact browser |
| Sandboxes | Isolated code/shell execution and resource limits | Execution output and sandbox status |
| Browser/computer | Adapter-based automation; optional language-server capabilities | Action history and relevant artifacts |
| Channels | Ingress, delivery, conversation mapping and interaction rendering | Channel configuration and delivery status |
| Signals | Durable notifications, state events and cross-process communication | Live updates and notification history |
| Connections | Provider credentials, external agents, MCP client/server, A2A and ACP | Connection setup and status |
| Classifiers | Structured classification and route selection | Classification results |
| Storage | Versioned contracts for runs, messages, memory, knowledge, telemetry and evals | Retention and storage health |
| Server/client APIs | Authenticated APIs, resumable event streams, middleware and request context | Local and remote environment connections |
| Identity/policy | Authentication, authorization, delegation and audit context | Roles, permissions and approvals |
| Observability | Traces, logs, metrics, costs, feedback and exports | Run inspection and operational dashboards |
| Evaluation | Programmatic/model scorers, datasets, experiments, multi-turn cases and CI gates | Comparison and regression reports |
| Developer tooling | Scaffolding, CLI, documentation, examples and project diagnostics | Project workbench |
| Deployment | Builds, artifacts, configuration, releases, workers and rollback | Environment and release views |

Provider coverage and protocol interoperability must be tracked individually. Having a model interface does not imply every provider feature works. A protocol name in the roadmap does not imply conformance before compatibility testing.

## 6. Core domain model

| Entity | Meaning |
|---|---|
| Organization | Administrative and billing boundary in team deployments |
| Project | Source-defined collection of agents, tools, workflows and integrations |
| Environment | Configuration and data boundary, such as development or production |
| Release | Immutable application artifact plus component/schema versions |
| Deployment | A release running in an environment |
| Agent / Tool / Workflow / Skill | Versioned capability definitions |
| Conversation | Durable interaction history across multiple runs |
| Run | One execution, pinned to a release and environment |
| Step / Attempt | A unit of execution and its individual attempts |
| Approval | A persisted request bound to a specific action and authorized reviewer |
| Trigger / Schedule | An event source and its configuration |
| Connection | A scoped reference to external access; secrets live in a credential backend |
| Workspace / Artifact | Execution resources and produced files |
| Evaluation / Dataset / Experiment | Quality verification definitions and results |

Local deployments can supply default organization/project/environment identities without exposing enterprise setup to a solo developer.

A conversation is not a run. A scheduled workflow may publish an assistant message into a conversation; a reply starts a new run linked to that conversation and originating message. This preserves the context needed to answer follow-ups about proactive messages.

## 7. Rust SDK and extension boundaries

Developers define components as Rust code. Typed authoring contracts produce runtime schemas for APIs, validation and Studio forms. Rust checks internal composition; external model output and API payloads still require runtime validation.

Public contracts cover model requests/responses, messages, content blocks, tool definitions, execution context, run state, errors, events and storage interfaces. Preserve provider-specific metadata through explicit extension fields rather than pretending all models behave identically.

The initial implementation is an Agent360-owned executor with a direct provider adapter. A second provider validates that the interface supports real differences. Existing HTTP, serialization, async and database libraries remain implementation dependencies.

Applications can use libraries without running the hosted platform. Durable background execution requires a runtime host and persistent backend; a direct in-process agent call must not imply production durability.

User code is compiled into an application artifact. Avoid loading arbitrary Rust dynamic libraries as a stable plugin ABI. In-process Rust extensions are built together; separately deployed components communicate through versioned APIs or supported protocols.

Credentials and principal context travel out of band from model-visible messages. Tools request scoped access from the execution context. A tool must not receive every secret configured for an environment.

## 8. Execution and recovery semantics

Run states include queued, running, waiting for input, waiting for approval, paused, succeeded, failed and cancelled. Transitions are persisted with event sequence numbers. The detailed state machine is an implementation design deliverable.

Every run captures the initiating principal, release, input, conversation references, applicable policies and limits. Child runs inherit a constrained execution context and cannot silently increase their parent's permissions or budgets.

Workers claim work using leases with fencing or equivalent protection against stale writers. Step completion and scheduling of subsequent work must be committed consistently. Trigger deduplication and transactional outbox delivery prevent avoidable duplicate dispatch.

External effects are not automatically exactly-once. Tools declare whether they are read-only, safely retryable or effectful, and may support an idempotency key. If a worker crashes after an external action but before recording its result, recovery must reconcile the outcome or request operator input rather than blindly repeat the action.

Approvals persist the proposed tool, arguments, policy context and expiry. Resumption authenticates the reviewer and rejects stale or already-resolved decisions. Editing the proposed action can require a new approval.

Cancellation propagates to descendants and cooperative tools. It cannot promise to undo an external operation already committed. Retrying a failed action and replaying a completed run are separate operations with explicit side-effect policies.

Studio can inspect snapshots and branch a new run from supported checkpoints. Historical external actions are not reversed by changing a snapshot.

## 9. Developer workflows

### Create and iterate

Proposed CLI experience:

```sh
agent360 init my-agent
cd my-agent
agent360 dev
```

Scaffolding creates a working Rust application, one typed tool, example configuration and development guidance. Development mode builds the application, starts a local runtime and opens or connects Studio. File watching can rebuild and restart safely; Rust code changes are not assumed to support transparent hot replacement. In-flight runs remain associated with their original release where supported.

Developers can invoke tools directly, chat with agents, run workflows and inspect the exact model input, selected context, tool arguments, results and errors subject to access policy. Sensitive values are redacted by default.

### Test and release

Developers run deterministic component checks and behavioral evaluations. A build creates an immutable artifact with a source revision, dependency lockfile and manifest. Local development may target the developer OS; cloud builds target the supported server platform. A macOS binary is not directly deployable to Linux.

### Self-host

The customer runs the application/server artifact, configures storage, secrets, authentication and workers, then connects Studio. Provide a container-based starter deployment and production operations guidance. Kubernetes should be an optional deployment target, not a prerequisite.

### Agent360 Cloud

The developer selects an organization, project and region, connects source or supplies an artifact, provisions environment connections, deploys to staging, evaluates and promotes the release. Proposed CLI commands include build, deploy, logs, runs and environments; exact syntax is deferred.

Promotion moves a release reference; it does not copy credentials or production data. Rollback routes new runs to an earlier compatible release. Existing runs stay pinned or undergo an explicit migration. Destructive database migration is not automatically reversed by application rollback.

### Managed customer cloud

The customer provisions an execution environment through an agreed bootstrap process and authorizes narrowly scoped management access. Agent360 operates the agreed runtime services; the customer retains defined responsibility for network access, cloud account policies and connected data systems. Upgrades, incident access, metadata export, backups and support obligations are part of the product contract.

## 10. GPUI Studio

Studio is a native developer and operations workbench, independently versioned from runtime deployments within a documented compatibility window.

| Workspace area | Functions |
|---|---|
| Projects and environments | Open projects; connect to local and remote runtimes |
| Component explorer | Inspect agents, tools, workflows, skills and schemas |
| Playground | Chat, invoke tools and submit workflow inputs |
| Run inspector | Timeline, graph, child runs, model context, errors and usage |
| Approval inbox | Review proposed actions and provide authorized decisions |
| Memory and knowledge | Inspect threads, sources and context selection |
| Evaluations | Manage datasets, compare experiments and inspect regressions |
| Connections | Configure scoped access and diagnose failures |
| Deployments | Build status, release promotion, health and rollback |
| Operations | Tasks, schedules, workers, budgets and audit records |

Studio caches views but the runtime remains authoritative. Reconnection resumes events from a cursor and fetches a current snapshot if retained events no longer cover the gap. Headless operation must support API/CLI approval handling without Studio.

GPUI is the committed desktop direction. A browser-accessible administrative console or embedded end-user UI is a separate future client decision; this design does not assume GPUI provides a production web interface. End-user channels remain independent of Studio.

Code stays authoritative. Editable prompts or operational settings must have explicit storage, versioning and override rules. Studio must distinguish source configuration, environment configuration and temporary playground changes to prevent silent drift.

## 11. Identity, isolation and data

Separate operator authentication, end-user identity and external-provider authorization. Auth360 can be an identity/delegation integration, but the agent execution must accept other identity providers through documented contracts.

Every API and background job carries environment and tenant scope. Authorization applies to run access, artifacts, connections, knowledge retrieval and approvals. Permissions propagate to child runs and are checked again when effects execute.

Cloud-hosted customer code and tools execute in isolated environments, not as unrestricted native plugins inside a shared control-plane process. Define sandbox isolation, filesystem boundaries, egress policy and CPU/memory/time limits before accepting untrusted workloads.

Connection secrets are encrypted in a designated backend, referenced by identifier and resolved only when needed. Tool results, traces and artifacts have retention and deletion policies. Debug inspection and support access are audited. Budget enforcement distinguishes estimated costs from final provider usage and handles concurrent reservations.

## 12. Storage and portability

Use SQLite for the initial local mode and PostgreSQL for server execution state, with object storage for larger artifacts. Vector retrieval and telemetry exports use adapters. These are proposed defaults, not requirements on every embedded SDK user.

Version persistence and API schemas. Separate execution-critical records from optional telemetry so exporter failure does not silently invalidate execution. Storage adapters publish a capability matrix: a backend may support conversations without supporting distributed work claiming.

Exports include definitions/configuration, compatible state and artifacts under an explicit manifest. Secrets are re-provisioned. Moving active runs across hosting modes is a later feature requiring release and checkpoint compatibility; application portability does not imply arbitrary live-run portability.

## 13. Delivery sequence and acceptance

All capability areas remain in scope. Each phase delivers complete user journeys rather than placeholder modules. No schedule is committed in this document.

| Phase | Deliverable | Acceptance evidence |
|---|---|---|
| 1 — Local agent execution | Rust SDK, provider, typed tools, streaming, conversation storage, CLI and GPUI playground | Scaffold and run an agent; inspect model/tool traffic; cancel execution; validate malformed tool input |
| 2 — Durable core | Run/step state, workflows, approvals, recovery, worker coordination and second provider | Restart during approval; resume once; reclaim abandoned work safely; handle ambiguous tool effects |
| 3 — Portable server | Self-host packaging, auth, scoped connections, channels, schedules, signals and subagents | Run the same project locally and remotely; reply to a scheduled message with context; verify tenant isolation |
| 4 — Managed cloud | Build/release control plane, environments, isolated workers, quotas, usage and backup operations | Deploy/promote/rollback; preserve in-flight release association; restore data; reconcile usage |
| 5 — Expanded capabilities | Advanced memory, knowledge, skills, sandboxes, browser/computer, protocol integrations and evaluation suite | Published capability tests and end-to-end examples for each module |
| 6 — Enterprise operations | Managed customer cloud, enterprise identity, policy and fleet management | Verify data-boundary contract, credential isolation, outage behavior and upgrade procedures |

Basic tracing, testing and access checks start in the earliest relevant phase; the sequence does not defer correctness or all evaluation work until Phase 5. Modules may advance earlier when required by an end-to-end scenario.

### Product measures

- Time from project creation to first successful tool-using run.
- Time from local success to a healthy self-hosted or managed deployment.
- Recovery success under controlled process and network failures.
- Duplicate effects and unresolved ambiguous effects during fault tests.
- Ability to explain a failed run using persisted execution evidence.
- Behavioral evaluation results across release changes.
- Compatibility results for running the same project across deployment modes.

Targets require baseline measurements before numerical commitments.

## 14. Decisions to finalize

1. Core license and the boundary between community and commercial packages.
2. Initial model providers and minimum supported server/desktop platforms.
3. Dedicated versus pooled Cloud workers, including isolation and cost targets.
4. Initial sandbox backend and credential storage integrations.
5. Studio editing scope and whether a web administrative client is needed.
6. Supported retention, backup and regional deployment policies.
7. Managed customer-cloud ownership and disconnected-operation contract.
8. Version compatibility, checkpoint migration and adapter conformance policy.

These decisions do not change the agreed product direction: an independent Rust agent execution with one portable application model, native GPUI tooling and self-hosted plus managed delivery.

## Reference baseline

Mastra was consulted to identify capability coverage, not as an implementation dependency. This document proposes Agent360 behavior independently. Mastra features have different maturity levels; parity is evaluated per capability and behavior rather than inferred from documentation headings.

- [Mastra documentation index](https://mastra.ai/llms.txt)
- [Mastra Agent Controller](https://mastra.ai/docs/harness/agent-controller)
- [Mastra workflows](https://mastra.ai/docs/workflows/overview)
- [Mastra durable agents](https://mastra.ai/docs/harness/durable-agents)
- [Mastra Studio](https://mastra.ai/docs/studio/overview)
- [GPUI upstream documentation](https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md)

This is a product design, not an implementation or deployment. Detailed API specifications, threat modeling, infrastructure sizing and delivery estimates follow from the approved product baseline.
