# Controlled skills, workspaces and interactive tools

## Context

Agent effect policies and scoped grants. Require workspace isolation before sandbox-backed coding.

| Family | Current evidence at 50e889e | Proposed Rust boundary |
| --- | --- | --- |
| [skills](specs/skill-resources/spec.md) | [Compiled Rust authoring and instructions](../../../../packages/sdk/src/authoring.rs) | `SkillCatalog::activate(SkillRef, Grant) -> ContextDelta` |
| [workspace](specs/agent-workspaces/spec.md) | [Restricted developer source access](../../../../apps/studio-web/src/api/source-sync.server.ts) | `Workspace::open(ScopedPath, Mode) -> ArtifactHandle` |
| [sandbox](specs/sandbox-execution/spec.md) | [Custom and Python step execution](../../../../packages/application/src/tasks.rs) | `Sandbox::spawn(Job, ResourceLimits) -> JobHandle` |
| [browser](specs/browser-sessions/spec.md) | [Task extension boundary only](../../../../packages/application/src/tasks.rs) | `BrowserSession::perform(ApprovedAction) -> Observation` |
| [voice](specs/voice-sessions/spec.md) | [Text and tool message contracts](../../../../packages/core/src/model.rs) | `VoiceSession::send(AudioFrame) -> AudioEvents` |
| [coding](specs/reviewed-patches/spec.md) | [Developer authoring SDK only](../../../../packages/sdk/src/authoring.rs) | `CodingSession::propose(WorkspaceRef) -> PatchSet` |

## Goals / Non-Goals

Agents handling files, audio or interactive sessions need revocable authority and bounded resource consumption. Scope is limited to the listed operations. Signatures illustrate ownership. Vendor selection, wire stability and compatibility with untested implementations remain open.

## Decisions

Resolve a scoped grant for each resource. Use a separate execution boundary for untrusted work and route proposed changes through the existing effect policy. Tear down all child resources on revocation.

Introduce read-only mounts and content-addressed skills first. Run a denial fixture for every isolation capability before permitting mutable jobs. Browser and voice sessions have independent lifetimes and capture permissions. Check workspace revision and patch digest together when committing a reviewed change. A sandbox failure must leave the original workspace intact.

First end-to-end fixture — when a reviewer approves the exact patch and its workspace revision remains current, only the approved changes are written and an audit receipt records the result.

## Risks / Trade-offs

A plain subprocess cannot guarantee isolation. Refuse unsupported isolation requirements before opening any resource.
