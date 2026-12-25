# Consistent SDK, CLI and Studio controls

## Context

Agent descriptors and execution-event-cursors. Keep compose-studio-and-retire-examples responsible for local startup.

| Family | Current evidence at 50e889e | Proposed Rust boundary |
| --- | --- | --- |
| [server](specs/public-api/spec.md) | [Axum API for application and run operations](../../../../packages/adapters/src/incoming/api/http.rs) | `ApiService::handle(AuthenticatedRequest) -> Response` |
| [client](specs/public-api/spec.md) | [Studio server functions and private gateway](../../../../apps/studio-web/src/api/index.ts) | `Client::run(RunId) -> RemoteRun` |
| [cli](specs/public-api/spec.md) | [Grouped CLI and configuration startup](../../../../packages/adapters/src/incoming/cli_groups.rs) | `Command::execute(Context) -> CommandResult` |
| [ui](specs/message-content-rendering/spec.md) | [Typed message rendering with interaction support](../../../../packages/application/src/messaging.rs) | `Presenter::render(Envelope, SurfaceCaps) -> View` |
| [editor](specs/studio-configuration/spec.md) | [Studio configuration, generation checks and source sync](../../../../packages/application/src/catalog.rs) | `Catalog::publish(Draft, Generation) -> ReleaseId` |

## Goals / Non-Goals

Operators need the same authorized commands and intelligible failure states from every client. Scope is limited to the listed operations. Signatures illustrate ownership. Vendor selection, wire stability and compatibility with untested implementations remain open.

## Decisions

Project typed application commands through Axum and the CLI. Keep private Studio transport behind TanStack server functions. Use one suite of request and error fixtures across clients.

Expose read-only discovery first, followed by authorized draft edits, publication and execution commands. Carry expected generation through the gateway and show a conflict without discarding local edits. Derive enabled state from published assignments for runtime and draft assignments for the editor. Reuse existing run controls and preserve direct SDK usage when no server is present.

First end-to-end fixture — when an authorized editor enables a registered tool in a valid draft, only publication makes it available to new runs and existing runs retain their pinned revision.

## Risks / Trade-offs

Client drift can hide fields. Negotiate versions, preserve read-only fallback and disable unsupported actions.
