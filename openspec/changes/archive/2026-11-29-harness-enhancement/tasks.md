# Tasks

## 1. Define and resolve component settings

- [x] 1.1 Add typed schema and factory contracts with names, descriptions, sensitivity, conditional requirements and safe defaults. Accept an injectable read-only environment source and typed overrides.
- [x] 1.2 Implement declaration aggregation, stable namespace and alias collision diagnostics, selector-first resolution, cross-field validation and grouped redacted errors.
- [x] 1.3 Expose discovery, deterministic template rendering and explicit generated-block checks or updates for `.env.example`. Cover mode annotations, secret safety, drift, repeat runs and preservation of handwritten content.
- [x] 1.4 Test custom component injection, override precedence, ambiguous storage selectors, inactive fields and simultaneous errors. Use spies to verify failed preflight and discovery do not initialize external resources.

## 2. Implement the reusable launcher

- [x] 2.1 Expose one SDK application launch entry point. Put startup orchestration in bootstrap above storage and incoming/outgoing adapters. Reuse existing agent execution and adapter entry points; handle standard arguments, memory/SQLite/PostgreSQL or injected storage, available state capabilities, runtime and CLI/API dispatch.
- [x] 2.2 Move standard Web and per-agent Slack setup into bootstrap and the incoming API adapter. Pass typed mode-specific settings to Slack, preserve legacy low-level entry points and require explicit trusted identity and linking policies.
- [x] 2.3 Test credential-free fixtures and manifest previews, both live-mode configuration matrices, duplicate variables and credentials, per-agent callback and reply isolation, and rejection of unauthorized linking. Use local fixtures for transport behavior.

## 3. Improve component authoring

- [x] 3.1 Add function-attached and compatible function-like macros that build an agent definition and owned registration from one key and infer tool input/output schemas from its handler. Prove they coexist with explicit entries and use the same configuration path.
- [x] 3.2 Add compile-pass and compile-fail usage examples for valid registration, missing arguments and incompatible providers or handlers. Document constructor alternatives and centralized configuration with modular handlers.

## 4. Migrate GTM agents and verify compatibility

- [x] 4.1 Use thin GTM agents startup and one central declaration with modular handlers, agent-owned policy, trusted identity and bootstrap launch. Preserve business behavior and current-compatible state; document approved renamed identifiers and environment/graph migration boundaries.
- [x] 4.2 Update the application guide, GTM agents README and generated template with before/after usage and mode-specific discovery commands; keep direct launch and Compose instructions accurate.
- [x] 4.3 Verify GTM agents terminal commands and stored run reopen, offline demo, Web/SSE/webhook and both authenticated manifest previews on isolated state. Validate Compose configuration using the sample environment.
- [x] 4.4 Run formatting, locked workspace build, strict Clippy, workspace tests and strict OpenSpec validation. Audit the workspace for package-to-app dependencies. Record any verification limits without changing existing live Slack acceptance status.

## Verification

- The GTM agents executable uses only the SDK as an Agent360 dependency. Cargo
  metadata confirms no workspace dependencies from packages to apps.
- Workspace formatting, locked build, strict Clippy and tests passed with
  61 tests passing and one optional disposable PostgreSQL test ignored.
  Macro doctests cover inferred tool schemas and invalid declarations.
- Isolated GTM agents checks covered CLI and SQLite reopen, the one-shot demo,
  generated environment template and discovery, Web chat/SSE/webhook,
  fixture Slack delivery deduplication, authenticated HTTP and Socket Mode
  manifest previews, and the GTM agents approval release.
- Strict OpenSpec and Compose configuration validation passed. Live Slack,
  the running Compose stack and actual environment values were left alone.

## 5. Final architecture acceptance

- [x] 5.1 Verify adapter-owned bootstrap and transport lifecycle, SDK launch re-exports and package dependency boundaries.
- [x] 5.2 Verify callable function attributes, missing-argument/incompatible-provider compile-fail examples and a single macro implementation home.
- [x] 5.3 Verify agent-owned policies through annotations and constructors, with central surfaces/delegation/history/memory/strategy enforcement and no redundant policy map.

Final evidence: locked build, strict Clippy, full workspace tests, ten authoring
integration tests and ten compile-fail doctests passed. Dependency inspection proves
no package-to-app edge and no application/SDK/adapter dependency from core/runtime.
Host-channel enablement is separately tested from agent permission. Bootstrap lives
in adapters; SDK reexports it. There is no separate bootstrap package or public
legacy execution alias. Env values and live member links were preserved.
