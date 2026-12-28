# Design

## Context

See [the proposal](proposal.md) for motivation. The current `agent360` binary lives in `packages/sdk/src/bin/agent360.rs`. It forwards two commands to SDK libraries. This checkout has no `agent360.workspace.toml`. Its only example lives under `apps/examples/gtm-agents`, has the application ID `gtm-agents-demo` and needs the repository root as its Docker build context. The existing SDK workspace inventory validates host grants, bindings and entry files for declared workspaces.

The browser currently uses TanStack Start server functions in `apps/studio-web/src/api/index.ts`. The JavaScript gateway holds sessions and handles requests. `compose.mjs` bridges a private harness socket. The optional Node source service invokes Rust source commands and the separate writer protects the checkout. The harness already implements the runtime API in Rust. The existing `apps/studio-web` Rust library is not the HTTP server.

## Goals / Non-Goals

**Goals**

- A new developer with Docker Compose and the required build and provider access can review the generated files, then start this example from the repo root in two commands.
- The same executable handles an external setup directory, a standalone app and a selected group of applications. Browser and CLI use the same authorized project identities.
- Keep a single browser origin and separate runtime, source and host administration privileges.

**Non-goals**

- No second CLI, Docker installation, automatic Git initialization, automatic migration of standalone state, provisioning real Slack apps or enabling public ingress by default.
- No change to how SDK applications execute, deploy or authorize operations. Studio never owns their databases.

## Decisions

### 1. Split host orchestration from serving

Add `apps/cli` and `apps/studio-api` to the root Cargo workspace. The former has package name `agent360-cli` and an explicit `[[bin]]` target named `agent360`. Remove the SDK binary after moving its process tests and retain the two SDK library entry points. Depend on the SDK from the applications, keeping packages independent of applications. Keep each example's own executable and `start-api` / `start-cli` commands intact.

`agent360 studio start` is the host's Docker Compose client. A private container entrypoint such as `agent360 studio serve` runs the Axum router from `agent360-studio-api` without invoking Compose again. The same binary can run the private connector role. No Docker socket enters a container. A separate Studio CLI would duplicate installation, project selection and version handling.

### 2. Make setup explicit and repeatable

From the root of this repository, the proposed default workflow is

```sh
agent360 studio setup
agent360 studio start
```

An external setup directory is independent of the source root. Both CLI paths resolve relative to the invoking directory.

```sh
agent360 studio setup --path "$HOME/dev/gtm-studio" --monorepo-root "$HOME/src/agent360" --project gtm-agents
agent360 studio start --path "$HOME/dev/gtm-studio"
```

For a workspace with two granted projects, selection can be saved and narrowed for a single launch.

```sh
agent360 studio setup --monorepo-root . --project sales --project support
agent360 studio start --project sales
agent360 studio start
```

Use the explicit root when supplied. Otherwise find the enclosing declared workspace or Cargo workspace and validate the selected application roots. A standalone project can serve as its own root. Reject ambiguity. Resolve `--path` independently, defaulting to the already ignored `.agent360/studio/` under the root. Look up saved setups by explicit path, current setup directory or the default location. Do not keep a machine-wide last-used project.

Use the SDK inventory when a workspace manifest or host binding configuration is present. Never bypass a missing or denied grant. Without a workspace manifest, identify standalone SDK applications by Cargo manifest, SDK entry point, matching source map and a supported launch recipe. Scan direct children of `apps/examples/` only in the example layout. Never invoke Cargo, execute repository code or source a shell file during discovery. Do not infer ownership from a directory name. Keep the GTM display selector `gtm-agents` separate from its standalone runtime namespace.

Use a versioned, typed local service recipe for each supported application. Ship the GTM recipe with the CLI. For other applications accept declarative project metadata under `package.metadata.agent360.studio` for a project-relative Dockerfile or pinned image, runtime port, health path, supported service kinds, config names and private admin connection. Validate against host-approved choices. Reject unsupported dependencies with a named diagnostic. Avoid arbitrary Compose fragments, host commands or guessed services based on Rust imports.

### 3. Generate a bounded Compose configuration

Write a versioned `studio.toml` with normalized source identity, selections, recipe and mapping fingerprints, stable port assignments, stack name and Compose digest alongside `docker-compose.yaml`. Use a deterministic service order and collision-checked identifiers. Print the paths, required configuration names and exact start command. Stage the complete output, reject symlink escapes, lock concurrent updates and publish atomically with recovery for interrupted replacements. Preserve user files. Repeat identical setup as a no-op. Permit deliberate selection updates only for an intact generated setup, showing changes before replacing it.

Render Compose from typed service descriptions using a YAML serializer. Resolve build contexts, Dockerfiles, secret references and bind mounts against canonical roots. Quote paths safely, handle Compose interpolation and deny unintended parent traversal. Keep secrets out of templates and output. Provide required input names, use explicit host configuration and build secrets for private package access, and isolate variables by project. Never load an unrelated working directory's Compose overrides or print expanded configuration.

| Service | Scope | Default GTM behavior |
| --- | --- | --- |
| Studio API and browser assets | One per setup | Loopback port 3000, private admin channels for selected targets |
| Application harness | Per project | GTM `start-api` on internal port 3600, loopback port 8000, health at `/health` |
| PostgreSQL and harness state | Per project | Health-gated startup, named data, token, socket and separate credential-key volumes |
| Telemetry | Per compatible setup | Initialization job, VictoriaLogs, VictoriaTraces and VictoriaMetrics with scoped service labels |
| Linked source access | Explicit opt-in | Private connector sockets and state, separate read and write grants |
| Slack ingress | Explicit opt-in | Off by default for generated stacks. Socket Mode needs no tunnel. HTTP ingress includes validation and restricted ngrok routing when selected |

Keep the existing root `gtm-agents` and `full` profiles and their HTTP tunnel behavior compatible. The generated default is independent. Composing the entire checked-in `full` profile would start unrequested ingress and bind GTM-specific paths. Do not silently attach a new project to an existing volume. Warn about existing stacks, occupied ports and the need for an explicit state migration. Allocate stable, distinct project ports in the saved setup and fail on runtime conflicts.

### 4. Start exactly the requested set

Validate the setup against trusted host grants, current project mappings and freshly rendered Compose content before running Docker. A digest supplied by the setup itself is insufficient authority. Use the saved selection when no override is provided. A launch override must be a subset. Compute the union of the selected runtimes and their dependency graphs. Use explicit Compose file, project directory, stack name, service arguments and a bounded wait. Pass arguments directly without a shell. Scope the shared Studio target list and mounted admin sockets to this launch via a generated, validated runtime override. Never expose inactive targets in the picker.

Build changed images as needed. Wait for initialization jobs, database and telemetry readiness, harness health, private admin connectivity and Studio health. Report the actual URLs and the approved sign-in procedure without logging tokens. Repeated starts reconcile selected services with the same volumes. Do not tear down previously running unselected services, prune orphans or delete volumes. Report those services separately in status. On timeout or interruption report partial state and a safe retry. `doctor` and `status` share read-only checks and stable JSON fields for automation.

### 5. Replace the browser gateway in stages

Retain React, TanStack Start's static client build, Tailwind, Bun and the shared UI. Build browser assets once and ship them with the Axum service. Use the existing asset names and route query semantics. Limit SPA fallback to browser navigation and route callbacks before the fallback. Remove Nitro deployment, server functions and Node relay when parity is proven.

Define the versioned operation contracts in Rust and check TypeScript client conformance against fixtures. Use explicit routes for sessions, targets, component reads and edits, source and review operations, surfaces, Playground, tests, evals, runs and traces. Inventory each gateway command and callback on the integration branch before retiring it. Keep operations typed and allowlisted. Use a streaming response for the existing POST test watcher so the browser can abort without credentials in a URL.

Use an opaque HttpOnly, SameSite cookie with a bounded server-side session, origin and host checks, expiry, body limits, timeouts and sanitized errors. Require secure cookies outside local development. Validate OAuth state once. Bind sessions to trusted project targets and drop streams and review credentials on context changes. Connect to the private harness socket directly or a host-approved endpoint. Pass through harness permissions and preserve consent, redactions, review checks and cancellation behavior. Never forward browser-selected destinations or arbitrary headers.

### 6. Keep local source authority isolated

Replace both Node implementations with one Rust connector implementation using the existing SDK source APIs. Run read-only and write-capable instances separately when linking requires different mounts. Use private Unix sockets, separate grants and state outside the checkout. A writer has no network, Docker socket, model credentials, Slack secrets or application database. The Axum service never receives a writable checkout.

A review binds caller, session, effective role, project, repository, branch, base, file digests, draft revision and exact patch. Revalidate all at confirmation, use a single-use ticket and preserve the recovery journal. Keep prompt-only and creation-only restrictions distinct. Reject unsafe paths, symlinks, collisions, stale state and unknown journal formats. Hosted Git connections retain provider-specific consent and review controls. A network-accessible writer inside the API would collapse these independently enforceable permissions.

## Risks / Trade-offs

- **Local absolute paths limit portability** → Regenerate the setup at its destination. Never rewrite application source or commit host paths.
- **Stale configuration or malicious checkout** → Validate discovery without execution, restrict recipes and mounts, recheck host grants and require an explicit start before building trusted code.
- **A single Studio service handles multiple projects** → Isolate sessions and transports, test colliding IDs and require a fresh sign-in on switch.
- **Different browser and server versions** → Ship paired assets and API, keep explicit version errors and exercise real browser flows on both sides of the transition.
- **Existing review data and credentials** → Verify compatibility against copies of prior state. Block incompatible writes with recovery guidance and keep volume identities stable.

## Migration Plan

1. Move the executable and update SDK process tests, container builds, docs and CI. Verify compatibility before removing the old binary target.
2. Introduce the generated stack and Axum service behind an explicit development choice. Exercise GTM and temporary standalone and two-project fixtures on unused ports.
3. Move login, reads, callbacks, streams, mutations and local review in order. Compare read-only results and isolated write fixtures. Never send the same mutation to both implementations.
4. Switch the browser and supported profiles after parity, then remove the Node services and obsolete scripts. Verify the current Studio creation, Slack setup, private chat and inspection flows on the integrated branch.
5. To roll back, stop the affected services, restore the prior matched images and Compose definitions and reauthenticate. Keep source changes, approvals, journals, credentials and database volumes intact. Do not run two writers against one checkout.

## Local agent settings and Compose consolidation

Use optional reader and writer profiles in the repository stack, retaining the project, volume names and isolation of the former overlays. Keep harness linkage explicit even if a connector fails. Use the current signed review flow with a distinct typed request, a per-branch settings permission and a separate review slot. Resolve settings from the verified SDK source inventory. For named model alternatives, keep the base binding and express an approved provider preference in Rust so fixture builds still work. Preserve each call budget’s existing source of truth and deployment ceiling. Show the patch before a separate local apply. Unsupported source shapes remain inspectable.
