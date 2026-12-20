# Design

## Context

The completed scheduled-workflow-fanout change supplies durable keyed child plans, delivery contracts, classified outcomes, explicit retry and queryable run trees. Slack bootstrap discovers authenticated installations after constructing application configuration. Conversations are application-owned records mapped to opaque surface thread references.

## Goals / Non-Goals

**Goals:** Prove webhook and fixture cron delivery, existing/new conversations, durable receipt recovery and contextual recipient replies. Only verified canonical users and matching installation links are addressable.

**Non-Goals:** Automatically discovering or authorizing workspace members, production daily schedules, model-generated digests, additional OAuth scopes, distributed exactly-once guarantees or sending to an unspecified second live user.

## Decisions

1. Keep notification content typed and transport-neutral: text plus existing-conversation ID or new-conversation intent. Application notification routes specify agent/surface and fail closed until transport binding. API bootstrap binds the configured Slack installation and adapter before accepting requests. This avoids credentials or protocol in the GTM app and avoids self-referential application/sink ownership.
2. An operator or registered cron service prepares a bounded batch. Validate every recipient, agent policy and conversation owner before fan-out. Persist an immutable target plan under the logical delivery key, including a stable new conversation ID. Keep scheduler/child execution ownership separate from the recipient's conversation ownership.
3. The application resolves canonical users and verified surface links. Existing conversations require one unambiguous matching surface mapping. Slack interprets its opaque thread reference internally. New notifications use chat.postMessage with the verified member ID, which opens/reuses a bot DM and returns channel/ts; no conversations.open or extra im:write scope is required. A new canonical conversation is a new Slack root message/thread, not a duplicate 1:1 DM channel.
4. The Slack adapter claims a bound logical request durably before posting, saves confirmed channel/ts receipts and returns classified rate-limit, rejection or uncertainty outcomes. Sending state after interruption is uncertain and never blindly retried. Operator reconciliation coordinates adapter and application records. Provider-supported IDs do not imply exactly-once delivery.
5. After a confirmed receipt, the application links the canonical conversation to the returned opaque thread reference and appends one agent-authored message with child/run provenance. Recovery repeats this local commit without posting again. Follow-up incoming user replies use the ordinary verified Slack dispatch path and recover that same conversation/history, including after restart. Other users cannot select it.
6. GTM registers a notification preparation graph, bounded fan-out and delivery child under an explicit operator-only webhook. It performs no model calls. A cron fixture uses the same preparation/delivery path with explicit test recipients and simulated time; no recurring live trigger is enabled. The live smoke test sends a labeled existing-thread and new-thread notification only to the confirmed member.

## Risks / Trade-offs

- Slack may accept a message without returning a receipt → retain uncertainty and require reconciliation.
- Recipient or destination confusion → validate installation, canonical owner and configured agent before any batch send; reject ambiguous mappings.
- Crash between send and history commit → persist adapter receipt and stable target plan, then repeat idempotent local history/link recording.
- Main-channel DM replies can start a separate Slack thread → contextual continuation is guaranteed for replies in the notification thread; document this surface behavior.

## Migration Plan

Add compatible notification DTOs and route registrations, bind transports at startup, add offline protocol/conversation tests, then enable the explicit GTM webhook. Rebuild only the API after checks, retain existing database/users/volumes, and perform only the authorized bounded test. No new SQL migration is needed. Existing fixture delivery and all previous examples remain usable.
