# Design

## Context

`packages/sdk/src/messaging.rs` and `packages/application/src/notifications.rs` support directed messaging. Existing workspace, memory and typed execution facilities supply primitives. This proposal packages selected behavior for use through changes 1–2.

## Goals / Non-Goals

**Goals** — Let developers opt into a small practical library with identical policy and audit behavior to their own definitions.

**Non-goals** — No mandatory presets, new provider commitments, hosted-only runtime or implicit credentials.

## Decisions

### Expose constructors

Group constructors under `agent360_sdk::builtins`. Build definitions from explicit configuration and return ordinary project handles. Provide a read-only descriptor list with schemas, effect classes, resource needs and required aliases. Pin versions as for custom entries. A preloaded global catalog would change discovery when a dependency updates.

### Include optional app and server definitions

Offer a Calendar read definition and a Scheduling MCP server definition with a list-events operation requiring a caller-supplied Calendar reference. Use the public Connected App and MCP server builders from change 1, including ordinary source, capability and dependency validation. Require an explicit endpoint reference for the server and independent configuration and grants for it and the app. Permit substitution of a compatible custom app reference. Selecting a server does not install the app or host the server. Unresolved references fail before activation. Ship deterministic fixtures and descriptors without promising provider coverage or a live service.

### Offer concrete compositions

Provide a summary agent, an extraction agent supporting caller-selected schemas and a fixed typed `extract::<T>` function that uses an explicit model through the host. Offer recall and bounded workspace operations as selectable tools or steps, plus origin reply and group notification steps. Compose a digest workflow from supplied summary and notification references. Require explicit registration of each constituent. Keep recipients, model choice, scope and limits outside the text sent to the model.

### Reuse policy boundaries

Pass retrieval, model, file and messaging requests through the standard host, authorization and receipt paths. Check scope, path confinement, byte limits and audience before access. Declare service needs for change 4 and block unresolvable actions pending change 5. Test mode supplies fixtures for effects. Presets expose operation needs only. A project developer can designate a shared service for an eligible operation through change 5. That selection stays outside the preset, its downstream calls and its copies.

### Show selections at the project root

Separate individually named SDK selections from locally authored functions, tools, agents, steps, workflows, triggers and integration declarations in GTM project.rs. Pass the selected Reply handle into GTM and HR flows. Register the selection with its stable SDK provenance and link the actual placements for where-used. Validate compiled dependencies against this list without importing them. Helpers can remove source boilerplate but must leave all choices visible to a reader. Keep existing lower-level APIs compatible outside the explicit project selection mode.

### Reusable trigger presets

Give Slack Message a stable reusable channel event key and a declarative event contract. Binding references a specific agent and workflow and requires separately configured ingress. Registering a preset never enables a listener.

## Risks / Trade-offs

- Changing an SDK default could affect old executions → retain pinned constructor revisions and reject implicit upgrades.
- A helper could obscure a write → disclose effects before selection and test a denial matrix against equivalent custom definitions.

## Migration Plan

Add the module without changing existing imports. Document minimal opt-in registration and a digest fixture. Removing a preset requires rebinding its consumers in a new release. Preserve prior versions for active executions.
