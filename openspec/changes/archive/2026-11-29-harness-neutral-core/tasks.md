# Tasks

## 1. Public foundation and agent execution ownership

- [x] 1.1 Rename contracts to core, move typed tools into core and Agent into application, add Executor and default AgentLoop adapter, update SDK and consumer dependencies; verify core validation tests and workspace compilation.

## 2. Runtime and independent agent execution

- [x] 2.1 Decouple runtime from SDK/default application agent execution, migrate CLI and existing integration tests, and add an independently authored agent execution test using core/provider/storage directly and through runtime; verify success, error, duplicate-ID behavior and dependency independence.

## 3. Documentation and integration verification

- [x] 3.1 Document both authoring paths and source migration, update workspace and OpenSpec status guidance; verify relative links and commands against the implementation.
- [x] 3.2 Run formatting, locked workspace build, strict Clippy, workspace tests and CLI demo; validate OpenSpec strictly and review final diff without committing.
