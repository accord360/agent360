# Tasks

## 1. Move the existing executable

- [x] 1.1 Add `apps/cli` to Cargo as `agent360-cli` with an explicit `agent360` binary. Move the SDK entry point, remove the duplicate target and verify `cargo build --locked -p agent360-cli --bin agent360` and workspace metadata.
- [x] 1.2 Move executable-level SDK tests to the CLI while keeping library tests in the SDK. Compare project and source JSON output, failures and denied access with existing fixtures under `cargo test --locked -p agent360-cli`.
- [x] 1.3 Update build scripts, source image builds and CLI references in the workspace and source provider guides. Verify their commands and the new `agent360 studio --help` examples with no running Docker daemon.

## 2. Discover projects and select the setup directory

- [x] 2.1 Implement independent `--path` and `--monorepo-root` resolution and saved setup lookup. Test default, relative, absolute, spaced and outside-checkout paths, conflicting setups and missing roots.
- [x] 2.2 Resolve single applications and direct example children without executing project code. Test the real GTM mapping, a standalone fixture, empty directories, invalid source maps, overlapping roots and symlink escapes.
- [x] 2.3 Reuse SDK workspace access checks and add repeatable `--project` and interactive multi-selection. Test duplicate IDs, partial grants, a denied manifest and noninteractive ambiguity with zero writes.
- [x] 2.4 Define versioned launch metadata and the bundled GTM recipe. Document supported dependencies and test that unknown service kinds, unsafe mounts and unchecked commands are rejected.

## 3. Generate Docker Compose

- [x] 3.1 Render the GTM harness, PostgreSQL, telemetry initialization, Victoria services and Studio with correct build paths, private sockets, health checks, dependencies and named volumes. Verify the generated file with `docker compose config --quiet` and an expected service list.
- [x] 3.2 Generate isolated per-project service names, networks, configuration references and port assignments. Test overlapping normalized names, multiple harnesses, shared telemetry and private admin access.
- [x] 3.3 Add explicit opt-ins for linked access and Slack transport. Test that default setup has no write mount or ingress, socket mode has no tunnel, and HTTP ingress exposes only approved callbacks.
- [x] 3.4 Write `studio.toml` and `docker-compose.yaml` safely and deterministically. Test interrupted and concurrent generation, unchanged reruns, existing files, changed selections and secret-free output with synthetic credentials.
- [x] 3.5 Document setup in the GTM and development guides. Verify the two-command walkthrough and custom destination example produce reviewable files without touching root Compose files or starting services during setup.

## 4. Serve the Studio API

- [x] 4.1 Add `apps/studio-api` as `agent360-studio-api` and an internal serving entrypoint. Test the Axum router, readiness, shutdown and static fallback with real deep links, missing assets and invalid API paths.
- [x] 4.2 Define the versioned browser contract and map every existing gateway operation, stream and callback to tests. Verify the TypeScript and Rust contracts use the same request, response and error fixtures.
- [x] 4.3 Implement scoped sessions and private harness transports. Test cookies, CSRF, untrusted targets, denied grants, project switches, expiry, logout, callback state replay and unavailable sockets.
- [x] 4.4 Port read and mutation operations, including sources, reviews, agent surfaces, workflows, tests, evals and runs. Compare authorized and denied responses with isolated fixtures and verify no double submission or sensitive error output.
- [x] 4.5 Implement streaming test responses and cancellation. Verify first-event latency before completion, ordered events, supported resume semantics, bounded slow clients and cleanup on disconnect or revocation.
- [x] 4.6 Document API boundaries and deployment settings. Confirm the documented private connection can reach the admin API while ordinary ingress cannot.

## 5. Preserve local review authority

- [x] 5.1 Expose SDK source discovery through the private Rust connector. Exercise approved and denied checkouts with the existing project and Git fixtures and verify a read-only mount suffices for browsing.
- [x] 5.2 Port scoped review, diff, ticket validation and conflict-safe application. Run disposable Git tests for prompt-only, creator and author grants, branch changes, additions, collisions, stale files and unrelated staged changes.
- [x] 5.3 Preserve journals, drafts and approvals across process restarts. Test recovery from interrupted writes, incompatible state and replay with no blind rewrites or loss of data.
- [x] 5.4 Document socket permissions and host configuration. Inspect the generated deployment to verify no web checkout write access and no network, Docker socket or runtime secrets on the writer.

## 6. Connect the browser and package Studio

- [x] 6.1 Replace server function requests and the test watcher with the typed same-origin client. Run Studio type checking and Bun tests, including SDK CLI and source fixtures.
- [x] 6.2 Produce static browser assets and a paired Rust image. Verify callback routing, assets and deep links in a container with no Node or Bun runtime and no build credentials in its output.
- [x] 6.3 Exercise the integrated Studio UI against Axum. Verify source previews, agent and workflow creation, Slack setup redaction, private Playground consent, Runs, Tests, evals and workflow boundaries with browser tests.
- [x] 6.4 Update Studio development and packaging instructions. Verify the documented development path targets Axum and no client bundle depends on gateway secrets or a JavaScript API handler.

## 7. Launch and inspect selected projects

- [x] 7.1 Validate saved configuration, root identity, grants, Compose availability, ports and required inputs before starting. Test tampering, missing Gemini configuration and occupied ports with no service mutations.
- [x] 7.2 Implement detached `studio start` using explicit Compose arguments and the selected service dependency set. Verify a fake Compose runner receives only the intended files, namespace, targets and safe environment for full and subset launches.
- [x] 7.3 Wait for init jobs, runtime and Studio readiness with a deadline. Test successful URLs, timeouts, partial failures, interruption and repeat starts without volume resets.
- [x] 7.4 Implement `studio status` and `studio doctor` with documented human and JSON results. Test redaction, exit codes, inactive projects and diagnostics without modifying a stack.

## 8. Verify migration and switch defaults

- [x] 8.1 Run `agent360 studio setup` and `agent360 studio start` in a disposable GTM checkout. Authenticate, inspect the catalog, restart and confirm persistent identities and stored state.
- [x] 8.2 Run a standalone application and a two-project fixture with the setup outside the source tree. Start one then both, verify scoped sessions and private sockets, and confirm unchanged saved defaults and volume identities.
- [x] 8.3 Switch existing Compose profiles and linked overrides to the Rust image after parity. Verify the existing persistence checks, compatible profile names and a rollback rehearsal against disposable data before removing obsolete Node entrypoints.
- [x] 8.4 Run workspace formatting, locked Clippy and tests, Studio production build and browser smoke checks, and `openspec validate studio-axum-api --strict --no-interactive`. Record integration evidence and outstanding limitations before archive.

## 9. Consolidate repository Compose and review agent settings

- [x] 9.1 Fold the two overlays into the root stack and verify ordinary, discovery and linked profiles, isolation and persistence.
- [x] 9.2 Support typed settings generation in the private Rust writer with independent branch checks, approved model selection, limits and stale review tests.
- [x] 9.3 Expose Settings editing, exact diffs, cancel and explicit local apply with clear read-only and rebuild guidance. Check browser behavior against a disposable checkout.
- [x] 9.4 Update documentation, validate the change and verify the local full stack, Slack connection and owner mapping.
