# GTM agent module layout

## Why

The example has two agents, but their directory also contains the module index,
configuration and two helper files. A reader should find one exported agent
per source file.

## What Changes

- Move the Rust index and call limits above the agent directory.
- Keep intake and follow-up implementation and tests inside the GTM agent.
- Update Studio bindings and document and test the layout.

## Capabilities

This source refactor preserves the existing `example-app-organization` and
`lead-qualification` contracts. It has no runtime behavior changes or spec deltas.

## Impact

Only the GTM example source layout, source map, tests and guide change.
Agent IDs, prompts, model policy, workflows and storage remain compatible.
