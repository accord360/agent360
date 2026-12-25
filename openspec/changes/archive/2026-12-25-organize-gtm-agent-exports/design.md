# Module ownership

## Context

The GTM example binary registers agents through `agents::gtm::build` and
`agents::hr::build`. The Studio manifest references Rust and prompt paths.

## Goals / Non-Goals

Keep both registration paths stable and reserve `src/agents/` for files
exporting an agent plus its `prompts/` directory. Preserve existing access
controls, fixtures, prompts and live provider behavior.

## Decisions

Use Rust's `src/agents.rs` module root so the directory lists only agents.
Move the existing limits to `src/agent-defaults.json` to retain JSON
validation. Keep the GTM handler and builder at the top of `gtm.rs`, followed
by private inline modules for intake and follow-up. Their independent tests
and internal names stay scoped. Shared helpers would suggest reuse by HR,
which has a different policy.

## Risks / Trade-offs

The GTM file grows. Keeping the handler first and grouping each implementation
with its tests makes the sections easier to navigate. Check that Studio maps
each agent and prompt to the current source and that existing offline tests
still pass.
