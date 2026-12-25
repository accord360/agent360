# Group GTM component sources

## Why

The GTM example spreads components, defaults, runtime setup and supporting
modules across the same source tree. Authors and Studio need a predictable
place to locate components by type.

## What Changes

- Reserve `src/agent360_src/` for agents, workflows, steps, tools and surfaces.
- Keep prompts with agents, move shared steps beside workflows and put
  notification workflow registration under workflows.
- Share Web and Slack declarations while each agent selects its channels.
- Update the source map, tests and contributor guidance.

## Capabilities

### Modified Capabilities

- `example-app-organization` moves the example's documented component paths
  and separates surface declarations from agent binding choices.

## Impact

The GTM example and Studio source references move together. Component IDs,
releases, prompt content, transport configuration and APIs remain unchanged.
