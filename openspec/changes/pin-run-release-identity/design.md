# Design

## Context

The [release module](../../../packages/application/src/releases.rs) and [release fixtures](../../../packages/sdk/tests/releases.rs) cover host-supplied artifact selection and metadata. A release label alone cannot identify what ran.

## Goals / Non-Goals

A pending approval survives promotion and rollback with the original executable, settings and current authorization.

Test with two previously verified release records in a disposable installation. Define the atomic selection operation here. The publication change invokes it after actual Git review and build checks. No new trusted publisher is introduced here.

## Decisions

### Admit and recover by release

Prepare the candidate separately. Verify the manifest, actual artifact, scoped configuration, storage compatibility and readiness before switching the environment pointer with an expected predecessor check. Record activation and audit together. A failed rollout leaves the old release available. Workers verify their release against the admission decision, including for queues, schedules and webhooks. An advanced branch is pending work. An artifact or configuration mismatch removes the affected worker from admission.

Atomically capture the release and configuration revision at root admission. Propagate that identity through calls, fan-out, approvals, retries and recovery. Route continuations to compatible retained workers or block with an explicit reason. A deliberate rerun on a newer release creates a separate linked root. Expose the immutable tuple through authorized API, CLI and Studio views. Correlate traces using scoped release and run IDs without high-cardinality metric labels.

For local builds record the original HEAD and dirty state of relevant staged, unstaged and untracked inputs at build time. Include workspace dependencies and lockfiles. Record the actual binary digest and effective configuration revision at launch. Mark missing, inconsistent or unverifiable evidence unknown and explicitly distinguish a later checkout change. Store no dirty patch or local absolute path. Dirty and unknown builds are local-only and cannot be promoted.

### Roll back by activation

Validate retained release eligibility, current authorization, configuration availability and schema compatibility. Create a new audited activation of the old artifact and snapshot under the same concurrency guard. Preserve Git and historical execution records. A permanent source reversal follows a reviewed revert through the normal pipeline. Never undo migrations or replay external effects as a side effect of rollback.

## Risks / Trade-offs

Garbage collection can break pending work. Retain every referenced build or block continuation explicitly.

## Migration Plan

Allow legacy records with unknown evidence. Enable pinning for new admissions before switching any production release.
