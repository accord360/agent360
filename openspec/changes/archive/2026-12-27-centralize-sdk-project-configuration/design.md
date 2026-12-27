# Design

## Context

The macro currently branches between compiled project startup and a named host calling deployment().run(build_inputs!()). GTM duplicates configuration in deployment/mod.rs and selects fixture factories inside both model profiles. The inventory-only and offline guide requirements change together.

## Goals / Non-Goals

Keep all project choices visible in project.rs and preserve component ownership. Keep secrets external. Avoid new provider dependencies for unrelated applications, changes to durable formats or changes to Studio permissions.

## Decisions

- Extend the typed project declaration with optional settings and named registrations. The compiled entry supplies SDK defaults, overlays explicit project choices and resolves only declared environment or CLI inputs with existing precedence. Validate references and trust policy before building one ApplicationDefinition. Use existing adapter bootstrap for command dispatch, stores, workers and shutdown. A renamed host callback would leave each author responsible for assembly.
- Register middleware in a sequence and construct the request chain in reverse so the first declared runs first. Preserve mandatory authentication boundaries. Keep implementations, constants, Slack policy, demo actions and historical workflow definitions in separately owned agent360_src modules. Provide typed hooks for those behaviors and let the SDK install them. Keep reusable release selection, hashing, inspection and recovery orchestration in SDK-owned layers.
- Bind Gemini through GTM's shared profile defaults with AGENT360_EXAMPLE_MODEL overrides. Validate GEMINI_API_KEY using the secret field before live startup. Keep manifest inspection credential-free. Inject fixtures only through test harnesses, excluding factories from normal builds. An offline Slack transport does not authorize simulated model responses. Demo assertions about exact model prose belong in tests.
- Preserve the named macro form for existing external callers pending a separate compatibility decision. Starter and GTM use only the zero-argument path.

## Risks / Trade-offs

- Source relocation may alter fingerprints. Compare manifests, preserve stable IDs and retained v4 definitions, and exercise recovery against previous pins before retiring the host. Reject unsupported recovery explicitly.
- Live demos incur costs and vary. Document bounds and use deterministic offline tests for CI. Keep real network verification opt-in.

## Migration Plan

Add SDK support first, port GTM registrations and tests, then remove its host and update Compose and guides together. Roll back the example and launch configuration as a unit if parity checks fail, retaining persisted state and release evidence.
