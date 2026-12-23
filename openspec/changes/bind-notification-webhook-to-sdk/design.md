# Design

## Context

The application persists a trigger destination per release. Fan-out plans also pin child graph IDs, versions, keys and invocation identity. Replacing a destination within one release breaks receipt replay.

## Goals / Non-Goals

Keep a single explicit SDK webhook binding and preserve durable delivery and historical behavior. Leave unrelated workflows and other SDK delivery APIs compatible. No live Slack traffic or new scheduler.

## Decisions

Bind a webhook to a registered sink and recipient limit. Use the SDK Notify Group task with keyed FanOutInput and the existing SDK delivery task. The graph runner requires execution plans for durable step paths, so keep those plans in an internal registry separate from project workflows. Surface the webhook's notification dependency without a project workflow reference. Reject conflicts and direct public calls to internal execution IDs.

Advance GTM to release v3. Retain v1 and v2 graphs and exact prior webhook mappings for receipt replay. Resolve nested calls, schema checks, approval continuation and fan-out recovery against the pinned release. Preserve v2 generation-only entry points as well as chat graphs. Never select a retired destination from request payloads.

## Risks / Trade-offs

An incorrect recovery alias could route a retry to the wrong child. Validate references at assembly, retain immutable plan comparisons and test reopening all three releases. Exercise authorized and denied batches with a fixture sink. Preserve existing child retry and receipt machinery.
