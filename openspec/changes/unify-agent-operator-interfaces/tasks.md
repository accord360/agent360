# Implementation tasks

## 1. Versioned command transport

- [ ] 1.1 Define the server contract around `ApiService::handle(AuthenticatedRequest) -> Response`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/adapters/src/incoming/api/http.rs`.
- [ ] 1.2 Implement the behavior to negotiate API versions and expose typed errors, scoped pagination and idempotent mutation keys. Verify with a regression test that when a caller reuses a mutation key with different content, the API returns conflict without applying a second command.
- [ ] 1.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Test version negotiation, typed errors, pagination and duplicate requests.

## 2. Remote client consistency

- [ ] 2.1 Define the client contract around `Client::run(RunId) -> RemoteRun`. Compile a minimal accepted example and compare its result with the baseline scope in `apps/studio-web/src/api/index.ts`.
- [ ] 2.2 Implement the behavior to preserve run identity, cancellation, cursor gaps and authorization errors across Rust and TypeScript remote clients. Verify with a regression test that when a remote cursor predates retained history, both clients surface the gap without submitting another turn.
- [ ] 2.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Compare local and HTTP behavior including cursor and auth failures.

## 3. Machine-readable command results

- [ ] 3.1 Define the cli contract around `Command::execute(Context) -> CommandResult`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/adapters/src/incoming/cli_groups.rs`.
- [ ] 3.2 Implement the behavior to offer stable JSON and documented exit codes for discovery, run control and inspection. Verify with a regression test that when a scripted inspection is denied, the process exits nonzero with the SDK error code and no protected details.
- [ ] 3.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Compare machine-readable output and exit status with SDK errors.

## 4. Interactive surface compatibility

- [ ] 4.1 Define the ui contract around `Presenter::render(Envelope, SurfaceCaps) -> View`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/messaging.rs`.
- [ ] 4.2 Implement the behavior to render tool and approval events using declared surface capabilities and verify action context on submission. Verify with a regression test that when a user opens an expired approval on a text-only surface, safe text remains readable and no decision can be submitted.
- [ ] 4.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Render a safe text fallback and reject expired action context.

## 5. Agent tool assignments

- [ ] 5.1 Define the editor contract around `Catalog::publish(Draft, Generation) -> ReleaseId`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/catalog.rs`.
- [ ] 5.2 Implement the behavior to let authorized editors discover eligible tools, inspect assignments and publish per-agent changes with generation checks. Verify with a regression test that when one agent disables a shared tool and publishes while a second agent retains it, new runs honor each assignment independently and stale drafts conflict.
- [ ] 5.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Conflict on stale edit and keep running work pinned through rollback.

## 6. Integrated acceptance

- [ ] 6.1 Run an offline integration fixture and assert that when an authorized editor enables a registered tool in a valid draft, only publication makes it available to new runs and existing runs retain their pinned revision.
