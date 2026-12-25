# Component source boundaries

## Context

The example's workflows currently contain their own directory of reusable
steps. The shared agent defaults, startup and Slack fixture setup are host
concerns. Studio reads trusted project-relative paths from its manifest.

## Goals / Non-Goals

Give authors one component root while preserving typed registration, channel
selection, approval rules and recovery. No new Studio UI or runtime source
discovery is needed.

## Decisions

Declare the categories in `src/agent360_src.rs`. Keeping Rust module wiring
there leaves the component folders free of index files. Preserve agent-local
qualification and follow-up modules in the GTM source and shared steps under
`steps/`. Place notification workflow registration under `workflows/`.
Return typed surface bindings from separate Web and Slack declarations.
The host still owns credentials, storage, defaults and connection fixtures.

## Risks / Trade-offs

A moved source can invalidate the entire Studio manifest. Verify all mapped
paths against the checkout and compare source keys with the runtime catalog.
Keep legacy workflow and step builders for compatible checkpoints and exercise
the existing offline recovery and channel-isolation tests.
