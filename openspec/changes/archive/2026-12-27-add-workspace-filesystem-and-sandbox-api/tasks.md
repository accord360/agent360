# Tasks

## 1. Workspace API

- [x] 1.1 Add a scoped workspace session with filesystem access and use it in mounted file tools.
- [x] 1.2 Bind optional sandbox execution with explicit approval, replay and staged export.

## 2. Verification

- [x] 2.1 Test filesystem review, isolation, revocation, sandbox authorization and replay.
- [x] 2.2 Document the API and run targeted Rust checks and strict OpenSpec validation.

## 3. Agent injection

- [x] 3.1 Configure runtime bindings in project.rs and inject scoped access into message handlers.
- [x] 3.2 Verify direct agent file and sandbox use, denial and replay, and document setup.

## 4. GTM application
- [x] 4.1 Register draft files and a bounded word-count command in project.rs and use both APIs in GTM and HR handlers.
- [x] 4.2 Verify the agent commands and existing chat and report paths and document use.

## 5. Workspace ownership and project identity
- [x] 5.1 Bind mounts, sandbox and runtime through one managed workspace selection.
- [x] 5.2 Move GTM and HR to the draft mount and promote identity to project settings.
- [x] 5.3 Verify access boundaries, application startup, generated sources and regression tests.

## 6. Workspace authoring

- [x] 6.1 Keep each GTM workspace inline in project! with reviewed execution policy in its workspace module. Verify source ownership and access controls.

## 7. Declarative workspaces
- [x] 7.1 Support a Workspace literal and registration in project!, preserving named component support.
- [x] 7.2 Migrate GTM and verify source ownership, mounts, commands and regressions.
- [x] 7.3 Register identity inside project!, distinguish agent and caller credentials, and test lazy access and rejection.
