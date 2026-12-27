# Proposal

## Why

GTM splits project selection and startup policy between project.rs and a custom deployment module. Even component tests import that module. Cargo defaults to simulated answers while Compose expects Gemini, so the same example can silently demonstrate different behavior.

## What Changes

- Make src/agent360_src/project.rs the single SDK configuration entry for minimal and customized projects. Register separately authored components and policies there.
- Let the SDK assemble and launch both examples with `agent360_sdk::launch!();`, preserving Slack, demo, inspection, releases and recovery.
- **BREAKING** Require live Gemini for normal GTM and HR execution. Reserve simulated responses for tests and explain missing credentials before serving.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `application-launcher` — unify configuration, defaults and ordered startup.
- `example-app-organization` — expand project selection and migrate GTM source and guides.
- `model-providers` — align Cargo and Compose Gemini behavior and isolate test doubles.

## Impact

Touches SDK macros, templates, adapter bootstrap, GTM, Compose inputs, tests and operator documentation. Preserve other projects' provider choices and existing durable identities.
