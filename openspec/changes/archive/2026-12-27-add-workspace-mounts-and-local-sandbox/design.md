# Design

## Context

See [the proposal](proposal.md). This design builds on the working tree for `standardize-sdk-component-authoring`. Its API examples below are proposed, not available in this checkout.

| Official reference | Observed baseline and decision |
| --- | --- |
| [Sandbox overview](https://mastra.ai/docs/sandbox/overview) | Mastra separates storage lifetime from command lifetime and documents host authority for local processes. Agent360's `packages/adapters/src/isolation/sandbox.rs` calls Docker even for `Sandbox::local(image)`. Keep that pinned-image path isolated. Introduce an explicitly trusted host adapter separately. |
| [Filesystem](https://mastra.ai/docs/sandbox/filesystem) | Mastra routes virtual prefixes across providers and distinguishes tools from mounts visible to processes, including FUSE and local links. `packages/adapters/src/isolation/workspace.rs` currently handles one in-memory tree with revision-bound patch approval. Extend this to multiple roots. Do not adopt automatic symlinks or rely on a working directory as containment. |
| [Skills](https://mastra.ai/docs/sandbox/skills) | Mastra discovers skills from configured paths and gives direct skills precedence. Build on `skill-resources` content pins. Require explicit disambiguation rather than silently shadowing an existing skill. |
| [Search](https://mastra.ai/docs/sandbox/search) | Mastra separates its searchable index from files and offers keyword, vector and hybrid modes. `packages/application/src/knowledge.rs` supplies scoped knowledge primitives. Add workspace revision tracking, a local keyword index and contracts for optional vector and hybrid backends. |
| [Computer](https://mastra.ai/docs/sandbox/computer) | Mastra gates screenshot, mouse and keyboard tools on desktop ability. The browser and channel sessions in `packages/adapters/src/isolation/sessions.rs` do not establish desktop support. Add a separate provider contract with a test desktop. |
| [LSP](https://mastra.ai/docs/sandbox/lsp) | Mastra's inspection requires a process manager, an installed server and matching project files. Agent360's bounded job wait and JSON renderer lack a duplex session contract. Define one with explicit root mapping and read-only inspection. |

These comparisons reflect the six official pages reviewed on 2026-12-26. They establish design inputs only. They do not certify equivalent provider coverage, behavior or UI.

## Goals / Non-Goals

Ship an offline file workspace, reviewable tool actions, a usable first-party trusted local command path and an independently isolated path. A project can adopt just files. Optional services must have tested contracts, usable reference fixtures and explicit unavailable states. Do not ship a cloud backend catalog, a hosted IDE, a terminal with arbitrary shell input, automatic Git operations, or a general desktop driver. Existing monorepo selection and tenant workspace identity are distinct from an agent's files.

## Decisions

### 1. Keep ownership visible

Use `AgentWorkspace` for the authoring concept, `Sandbox` for the portable execution declaration and `LocalSandbox` for the SDK's first-party host backend. Reuse the public SDK attributes, explicit builders and owner-derived source mapping. Avoid a second registry or wrapping each file operation in a project-specific tool.

Proposed Rust excerpts, with constructors and typed selectors supplied by the SDK:

```rust
// agent360_src/project.rs
agent360_sdk::project! { "coding";
    model_profile(local_model);
    workspace(code);
    sandbox(checks);
    agent(reviewer);
    workflow(verify_patch);
}

// workspaces/code.rs
#[agent360_sdk::workspace(name = "code")]
fn code() -> Result<Configured<AgentWorkspace>> {
    AgentWorkspace::builder()
        .mount("/repo", LocalFilesystem::binding("checkout").read_only())
        .mount("/tmp", MemoryFilesystem::per_run().limit_bytes(1_048_576))
        .mount("/reports", Filesystem::binding("reports").review_writes())
        .tools([Files::List, Files::Read, Files::ProposeWrite])
        .skills(Skills::from("/repo/.agents/skills").allow(["lint-guide"]))
        .search(Search::keyword().under("/repo/docs"))
        .build()
}

// sandboxes/checks.rs
#[agent360_sdk::sandbox(name = "checks")]
fn checks() -> Result<Configured<Sandbox>> {
    Sandbox::builder(LocalSandbox::trusted().command("format-check"))
        .workspace("code")
        .stage_input("/repo/src/lib.rs", "src/lib.rs")
        .capture_output("result.json", "/reports/result.json")
        .timeout(Duration::from_secs(15))
        .max_output_bytes(65_536)
        .build()
}
```

The named `format-check` command in the deployment fixture runs a pinned, trusted checker over data and writes JSON into scratch. No untrusted repository script runs on the host. A different, isolated backend is required to build an untrusted checkout. The project file selects the workspace and Sandbox only once. Agent and workflow snippets below use those selections inside their own declarations.

```rust
// agents/reviewer.rs, in the LlmAgent builder
.workspace("code", |access| access
    .files([Files::List, Files::Read])
    .skill("lint-guide")
    .search(SearchMode::Keyword))

// workflows/verify_patch.rs, inside Workflow::deferred
let files = ctx.workspace("code")?;
let check = ctx.sandbox("checks", &files)?;
let verify = check.command::<CheckInput, CheckReport>("format-check")?
    .review_required();
```

The reviewer gets no command or write tools. The workflow requests a named operation through the same typed step and receipt policy as user-defined commands. If an agent needs commands, it must explicitly bind the selected Sandbox and permitted operations. A command grant never grants output publication.

`Configured<T>` is the common typed builder result for richer settings. Both the existing literal and the builder result lower through the same attribute and explicit selection API. This avoids changing the fields required by existing Rust literals or carrying a global map of hidden configuration.

Use `workspaces/code.rs` for mounts, limits, tool defaults, skills and search. Use `sandboxes/checks.rs` for process requirements and optional desktop or language-server sessions. A consumer requests specific capabilities. Keep concrete roots, credentials, executable paths, pinned digests and trust decisions in typed deployment bindings resolved by the launcher. No credentials enter a declaration or source index. Built-in filesystems, tools and providers are explicit values on their owner. Project import, inspection or selection never opens a handle. Reject duplicate names, unknown dependencies and cycles before allocation. Preserve builder and macro parity and the existing one-call launcher.

### 2. Route virtual paths once

Use a workspace-scoped router with a single rooted mount as shorthand for a filesystem. For multiple roots, synthesize parent directories from visible mount names. Disallow root plus children, nested mounts and overlapping physical namespaces unless the latter are proven disjoint by the provider. Reject conflicting case or normalization aliases at assembly. No longest-prefix shadowing or fallthrough. Match complete segments, so `/repo` never accepts `/repository`.

Adopt a conservative portable grammar initially. Accept UTF-8 API input only as canonical absolute slash-separated paths using ASCII letters, digits, underscore, hyphen and dot per segment. Reject dot segments, repeated or trailing separators except root, percent escapes, controls, backslashes, reserved device names, drive prefixes and oversized inputs. Decode the transport once. Limit to 512 bytes and 64 segments. A provider receives an opaque relative path, never a caller-selected OS path. Validate returned names too. Cross-mount rename and link operations are unavailable.

Publish a `WorkspaceFilesystem` adapter interface with capabilities, scoped open, bounded list/read, revision checks, conditional mutation, close and optional snapshot export. Include memory and local-root implementations and a custom backend in a consumer crate. Anchor local access to an operator-approved directory handle. Traverse relative to handles without following links, restrict file types, refuse hard-linked aliases, special files and unsupported platforms, and bind replacement to checked parent and file identities. Require exclusive control or a storage-native conditional commit for writes. A preflight string check followed by an unrelated path open is insufficient. Apply aggregate file, byte, request and lifetime limits including paginated and streaming reads. Integrate the existing patch digest and approval flow in `packages/sdk/src/builtins.rs` with immutable content revisions, operation IDs and per-mount quota reservation.

### 3. Scope instances and execution views

Derive a private lease key from the tenant, selected project and deployment, definition digest, caller mode and subject, consumer path and run. Default to per-run lifetime. Explicit durable thread scope additionally requires a verified thread and per-user partition. Each nested consumer receives an attenuated handle. Intersect workspace tools, mount policy, requested access, approved run grants, current revocation and adapter ability at each operation. A service connection for one operation cannot authorize sibling access. Pin opaque binding revisions, never credentials. Refuse unintended aliasing when one store serves multiple projects.

| View | Contract |
| --- | --- |
| Tools only, default | No transfer to an execution provider. A workspace works without any Sandbox. |
| Shared | Require provider proof of the same scoped tree and revision, enforceable read-only boundaries and an explicit mapping to the job root. Reject arbitrary host mounts. Offer writable sharing only for authorized private scratch. |
| Staged | Materialize only the authorized manifest into a private job directory. Verify digests before launch. Capture bounded regular files by declared relative names. Reject extras in the export set, links and stale inputs. Present a diff or use an explicitly authorized artifact sink. Never mirror the entire directory back. |

A tool policy protects operations mediated by the SDK. An OS process can reach other resources its account can access. Staging limits intentional transfer, not native process authority. A view requiring enforced confinement cannot use the trusted host adapter. Missing capabilities return a typed denial before partial work and never trigger an implicit transfer.

### 4. Distinguish trust and lifecycle

Expose one `SandboxBackend` capability descriptor and a run-owned lease with prepare, spawn, bounded stdin and stream readers, status, cancel, reconcile and close. Require launch-time revalidation of executable identity, permissions, deployment mode, view and resource ceilings. Provide typed denial reasons such as `unavailable`, `scope_denied`, `view_mismatch`, `isolation_required`, `stale_revision` and `outcome_unknown`. Missing optional capabilities disable only their own tools. A required one blocks its consumer before any external action.

`LocalSandbox` ships disabled. Require two independent choices, an explicit developer declaration and an operator opt-in on a trusted single-operator development host. Start with Unix process groups and a pinned absolute executable plus typed argument constraints. No shell interpolation, ambient credentials, inherited file descriptors, automatic tool installation or implicit PATH lookup. Give each job private temporary storage, an allowlisted environment and a deadline. Limit output while draining pipes. On cancellation or timeout, terminate the owned group, escalate after bounded grace, reap and clean up. Deny unmanaged detached commands. This is best-effort lifecycle management for trusted commands, **not** kernel, VM, network, CPU, memory or filesystem isolation. Native processes may escape a process group. Unsupported platforms and hard isolation policies fail before launch. Never run user-controlled code in this adapter on a shared worker.

Keep Docker's pinned, network-restricted isolated jobs separate. Only advertise limits proven on the chosen adapter. A third-party backend uses the same capability and conformance tests. Keep durable operation receipts keyed by the authorized placement, operation ID, input digest and revision. Record intent before spawn and completion before acknowledgment. Reconcile active jobs on restart by verified lease identity, never PID alone. A completed receipt prevents repeat effects. Unknown outcomes require operator review. Release in reverse acquisition order, quarantine failed cleanup, retry scoped cleanup and never delete durable roots. Expired private scratch is swept independently.

### 5. Add optional services without ambient permissions

- **Skills.** Bound discovery to declared readable roots, depth, counts and sizes. Parse SKILL.md metadata separately from content. Resolve a qualified name and reviewed digest including referenced assets on activation. Instructions cannot expand grants. Deny ambiguous duplicates, changed content, hidden scripts and out-of-root references.
- **Search.** Start with offline BM25 over scoped chunks and a stable path tie-break. Keep index keys partitioned by lease namespace, root policy, backend and content version. Explicit refresh and authorized write events update the index. Track deletions, invalidate changed grants and recheck each hit before ranking or counting. Purge on expiry. Add optional vector retrieval with explicit embedding authorization, dimension and revision checks. Hybrid uses deterministic rank fusion. Test with local synthetic vectors. External embedding requires independent egress and content permission.
- **Computer.** A selected desktop-capable provider may offer frames, pointer or keyboard actions. Require explicit consumer grants, expiring private sessions, bounded image dimensions and separate live confirmation for interactive side effects. Frames and input stay out of logs and durable state. Supply a test-only simulated desktop. LocalSandbox cannot control the host desktop.
- **LSP.** Pin the server executable, restrict its project tree, require a duplex channel and prove virtual-to-server URI mapping for the same revisions. A verified read-only snapshot works when the server sees exactly those bytes. Disallow implicit downloads, plugins, workspace edits and execute-command requests. Reject untrusted project initialization on the host. Support hover, definitions, implementations and diagnostics with bounded requests and UTF-16 positions, scope-check all returned locations and restart on stale state. Use a deterministic protocol fixture and an optional installed-server smoke test.

### 6. Make capability and revision evidence usable

Expose safe mount modes, visibility, quotas, prerequisites, denied reasons and where-used links through authorized CLI and Studio projections. Show declared versus effective tools in agent and workflow context. Place a trust warning next to local execution. Link each choice to its owner with protected source review and affected consumers. Never derive access from a UI choice. Default Playground to isolated mocks, separate draft comparisons, and bind any permitted live confirmation to the exact operation and revisions.

Correlate lease, operation, time, byte counters, sanitized status and cleanup spans with the pinned run and consumer. Keep logs private and metrics limited to bounded capability, adapter class and outcome labels. Never export raw arguments, environment, paths, text, images, embeddings, typed input or credentials. Privileged artifact retrieval is a separate authorized read.

## Risks / Trade-offs

- Host command misuse → require explicit trust and a checked executable policy. Show unsupported isolation honestly.
- Path races or backend aliases → deny unsafe adapters. Require adversarial conformance tests for scoped reads and writes.
- Durable files outliving grants → separate retention from access and recheck on every read, query and resume.
- Optional services add process and storage costs → no default activation, bounded queues, idle shutdown and quota attribution.

## Migration Plan

1. Land the authoring prerequisite first. Keep the old `RuntimeWorkspace` limits and `Sandbox` renderer shape readable. Lower them into versioned internal descriptors instead of adding mandatory fields to public Rust literals. Provide adapter conversions and compare old and new source indexes before changing GTM.
2. Ship passive readers and source projections before enabling consumers. Existing `isolation::Sandbox::local(image)` continues to mean the pinned Docker provider. Keep all new execution features off by default.
3. Migrate `workspaces/lead_reports.rs`, `sandboxes/report_builder.rs` and the render consumer in `workflows/lead_qualification_report.rs`. Preserve the original IDs, read-only input.json, scoped report.json, 512/1024 byte budgets, 900-second retention, one-second renderer deadline and no network. Keep fixture formatting explicitly selected and separate. Prove no additional assessments, sends or renders after interrupted persistence.
4. Run activation, rollback and old-run recovery on disposable data. Restore the prior reviewed release for new runs on rollback. Retain earlier receipts and pinned readers for outstanding work. Block cutover on unsupported state or failed cleanup rather than silently discarding data.
