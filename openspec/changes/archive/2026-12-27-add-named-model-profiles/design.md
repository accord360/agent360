# Design

## Context

SDK Model already shares a provider and owns GenerationOptions. The example's agent360_src/project.rs registers gtm-model and hr-model and supplies alternatives, ceilings and test permission separately. Application catalog.rs, sources.rs and playground expose string choices. Studio agent configuration and Playground consume those choices. See proposal.md for motivation.

## Goals / Non-Goals

Keep one portable, explicit project graph and one compatibility decision for discovery and execution. Exclude automatic fallback, model discovery by network, billing, latency guarantees, new media transports and global Studio model management.

## Decisions

### Select complete values

Use an immutable SDK profile value with a stable project key, provider binding reference, concrete model ID, generation options, required operations, directional media sets, limits and optional cost/latency hints. Reuse the existing model registration and source mapping. Sharing a client is safe because overrides copy options. Resolve shared defaults first, then explicit profile overrides including clearing inherited thinking. Requirements accumulate and ceilings can only tighten. Reject duplicate or unresolved keys and invalid ranges at assembly. Keep credentials in host-created clients.

Illustrative Rust spelling, with agent declarations remaining in agents/gtm.rs and agents/hr.rs

```rust
let base = ModelProfile::new(gemini_binding, selected_id)
    .max_output_tokens(1024).call_ceiling(4);
// Apply Minimal only for the default ID before deriving profiles.
let sales = base.clone().prefer_latency(Latency::Low);
let people = base.clone().prefer_cost(Cost::Low);
// Inside project!
model("gtm-model", sales) @ models::gemini_flash;
model("hr-model", people) @ models::gemini_flash;
// Agent constructors reference "gtm-model" and "hr-model" respectively.
```

Allow several agents to reference one name. Each has an explicit approved subset on its configured provider. Give alternative IDs their own named values. A raw ID alone loses option identity.

### Resolve on the server

Application intersects registered, authorized, agent-approved names with policy and binding availability. Combine profile and agent needs including enforced tool, schema and actual input constraints. Validate thinking level, sampling and token bounds using exact adapter rules. Reject conflicting minima and maxima. Effective calls use the smallest reviewed, profile and host limit. Hints never confer eligibility or change execution.

Reuse core ModelCapabilities::require for strict operations. Require matching passing adapter/version/model/operation evidence with suite and environment shown. Offline contracts establish protocol coverage only. Require live evidence where explicitly demanded. Unknown, preview, declared or unsupported cannot satisfy strict needs. Model input and output independently for text, image, audio and video. Missing evidence or missing end-to-end representation blocks required directions, including image generation even with image input support. Preserve existing ordinary defaults and implicit operations under current validation. Do not invent strict requirements or vendor evidence for legacy paths. Cover fixture operations with their own contract tests.

Return stable key, display label, effective settings and evidence scope for eligible options plus separate safe reason codes for authorized exclusions. For example, “Image output has no verified support. Choose a text output profile.” Hide unauthorized names. Recompute on edit, test, compare, review, publish and run against the relevant revision. Reject stale submissions before side effects. Include profile digest in external test confirmation and invalidate on change.

### Preserve identity

Map definitions and agent references to reviewed sources and dependencies. Show affected agents and effective differences before publication. Studio drafts select delegated names only. Definition changes follow source review. Persist canonical nonsecret resolved settings, key, binding identity and revision digest in the published snapshot and run pin. Reuse existing revision storage where possible. Resolve retries and resumes from that pin under current permissions. Fail closed if unavailable, never substitute the latest definition. A pin preserves configuration, not vendor behavior.

## Risks / Trade-offs

Shared edits can affect several agents. Show the dependency impact and leave old snapshots immutable. Evidence can lag adapter changes. Explain exclusions and retest exact bindings. Avoid leaking client state by serializing only allowlisted fields.

## Migration Plan

Ship additive snapshot readers first. Retain direct Model and historical raw selections with their original settings. Map editable legacy values only on unique equivalent matches within agent scope. Require explicit reviewed choice for ambiguity. Replace Models::gtm/hr, alternatives and ceiling with registered profiles, retaining host mode selection and reply policy. Keep Gemini 3.1 Flash-Lite, both existing Flash alternatives and host override semantics. Bind fixture/gtm and fixture/hr separately offline. Switch Studio after server support. Roll back by selecting a prior compatible release while retaining readers for pinned runs.

## Open Questions

Exact builder names and hint vocabulary remain open. Start with optional qualitative preferences. Future live evidence requirements beyond explicit policy and quantitative cost or latency objectives need separate decisions.
