# Design

## Context

The checkout has Web and Slack chat surfaces. Cron and webhook are triggers. The original GTM and HR helper generated text with TypedStep::agent. Generate Response now owns generation and Reply owns conversation delivery. Studio groups placements by definition and version.

AgentChat.tsx awaits one playground result. HTTP chat_stream in packages/adapters/src/incoming/api/http.rs exposes events from a dispatch result. Slack progress and status updates are separate from final replies. The provider guide defers model streaming. Existing notification preparation, Slack thread mapping, delivery receipts and fan-out recovery provide the foundation for proactive delivery.

## Goals / Non-Goals

**Goals**

- Let a developer compose a messaging workflow from SDK imports alone, with an application-supplied transport configuration and authorization policy.
- Make audience, content, delivery mode, availability and partial results understandable before and after execution.

**Non-Goals**

- Creating a group chat service, automatic audience discovery, cross-surface memory sharing, arbitrary group membership expansion, new model-provider streaming implementations or unrestricted A2UI support.
- Running project code in Studio, making the playground a notification sink, or changing source publishing.

## Decisions

### Public converter boundary

Expose SurfaceConverter first. Its input is validated A2UI 1.0 plus opaque authorized action bindings. A converter declares incremental support and returns presentation data or an unsupported error. Register a converter per named surface. Ship ReactWeb for accessible React chat with shared shadcn/ui controls and Tailwind CSS and Slack for Block Kit. A developer can wrap either or supply a replacement. Adapters own actual delivery. Keep presentation separate from workflow output, authorization, receipts, and audience selection. No model is needed.

Text is input shorthand. Normalize it to createSurface with a Text root and cumulative updateComponents for increments. The step emits one content object containing both a2ui and text, including streams, with accessibility policy and routing metadata kept separate. Never synthesize UI from JSON-looking text. Use converted content only at the consumer boundary.

### One SDK library with three definitions

Use the SDK facade for typed constructors and trusted descriptors, core for portable content, results and host contracts, application for authorization and orchestration, runtime for checkpoints and adapters for transport. This preserves dependency direction. Register the SDK definitions automatically during standard assembly with a reserved origin that application metadata cannot forge. Registering a definition neither installs a transport nor enables delivery.

| SDK ID at version 1 | Studio name | Input | Result |
| --- | --- | --- | --- |
| sdk.reply | Reply | Verified conversation content | Reply receipt |
| sdk.notify | Notify | One addressed message | Delivery receipt |
| sdk.notify-group | Notify Group | Bounded addressed messages | Batch report with child references |

Define a separate authorized definitions collection alongside existing placement records. Join on trusted origin, ID and version. Expose input and output schemas, effect and recovery policy, supported audiences, formats, mode choices, route requirements, safe disabled reasons and visible usages. Keep definition IDs separate from node IDs. Older servers with no metadata retain project entries with no guessed badges.

Studio shows a searchable Built-in filter and text badge in Steps, details, composition choices and graph nodes. Search for Stream Reply finds the one Reply definition with streaming options. A separate step would duplicate routing and introduce ambiguity on final-only surfaces. Display private versus shared visibility and one post versus per-person sends before confirmation. Offer read-only SDK documentation, preview and permitted workflow links. Editing a placement never edits an SDK definition.

### Proposed public SDK examples

Illustrative API for future compile tests. These names are proposed. The constructors return typed steps accepted by WorkflowBuilder. Each sample takes its input from the workflow or the preceding typed node. The host supplies the verified origin or registered route. No application-defined delivery handler is required.

```rust
use agent360_sdk::{WorkflowBuilder, messaging::{
    reply, notify, notify_group, Mode, Content, Destination, Notice,
}};

let private = WorkflowBuilder::new("private-reply")
    .then(reply("respond").mode(Mode::Auto))
    .build()?;
let shared = WorkflowBuilder::new("channel-reply")
    .then(reply("respond").mode(Mode::FinalOnly))
    .build()?;
let single = WorkflowBuilder::new("reminder")
    .then(notify("send", "slack-notifications"))
    .build()?;
let batch = WorkflowBuilder::new("reminders")
    .then(notify_group("send", "slack-notifications", 16))
    .build()?;

let text = Content::text("Review the Acme lead");
let card = Content::a2ui_v1(messages, "Acme · 12 seats")?;
let first = Notice::new(Destination::new_conversation(alice), card);
let second = Notice::new(Destination::new_conversation(bob), text);
let batch_input = vec![first, second];
```

Provide a typed String-to-content adapter for existing generators and a streaming producer contract for incremental text or UI frames. A completed String always counts as final. Group ingress requires a shared-safe producer with no private retrieval. Validate inputs, effect classification and reachable reply paths at assembly, then guard dynamic branches at runtime. Reply is terminal for the originating turn. Nested workflows may generate content but cannot implicitly claim another turn's reply. Notify receipts are operational results and must never be echoed as chat content.

### Route by verified context

Persist a host-issued reply reference on ingress. Resolve tenant, application, agent, installation, surface, caller, audience, conversation and thread from trusted state. Never infer audience from a channel name, user text or model output. Validate policy before fetching context, on resume and before every effect. A shared origin needs an explicitly approved shared route and visibility policy. Reject ambiguous visibility, private memory and per-person data in a shared response. Do not copy the caller's private answer to a channel or fan out a shared answer as DMs.

An explicit reply claims the turn's existing logical send identity before output. The normal Web response or Slack adapter consumes that claim exactly once. Suppress implicit delivery even on partial failures. Persist the canonical result and receipt for retries. Leave implicit delivery intact for existing graphs with no explicit reply. Use an effectful delivery contract and distinguish recoverable sends from uncertain effects. Never claim exactly-once external delivery when the transport cannot confirm it.

| Verified situation | Proposed behavior |
| --- | --- |
| GTM private Web chat, ordinary JSON client | Reply returns the final result on the same turn. No Slack send. |
| GTM Web chat, incremental producer and compatible authenticated stream | Automatic Reply emits ordered content updates, then one completion. |
| GTM Slack DM via HTTP or Socket Mode | Reply uses the original team, installation, channel and thread. Status may appear before the final response. |
| GTM approved shared Slack thread | Reply posts one shared summary to that thread. |
| Current private Web chat, HR Slack, cron or webhook without a reply origin | Shared Web replies and HR Slack are unavailable. A trigger without an origin can use authorized Notify only. |
| Authorized cron reminder to Alice and Bob | Notify Group sends Alice and Bob separate new bot DM roots. Each recipient sees only their own content. |
| Web destination with no registered proactive sink | Notify is unavailable. An open chat tab does not establish a durable inbox. |

### Negotiate content and streaming separately

Compute capabilities per bound route and client from declared transport support, live installation, current permissions, renderer profile, action return channel and producer. Show conditional support in Studio and resolve again at admission. Validate the representation first. A required interaction cannot be lost through a text downgrade. FinalOnly buffers a bounded result. Auto uses a real incremental path when available or records why it chose final. StreamRequired fails before any visible effect if incremental delivery cannot be guaranteed. Notifications always send final content.

Add an authenticated Web content stream distinct from execution-event replay. Use a turn-scoped sequence and cursor, bounded buffering, backpressure, cancellation and explicit completion. Producers pass validated content frames while still running, never simulated token chunks from a completed result. Distinguish provider output from SDK fixture streams. Streaming requires a policy-safe prefix and completed approvals. Never emit private reasoning, tool arguments or content requiring whole-result validation. Initially render Slack final content only. Coalesce incremental A2UI to one final snapshot on that path. Only advertise a future incremental Slack path after verifying real content updates and recovery. Once visible, never restart as a new final post. Resume from a verified cursor or mark interrupted and reconcile.

### One content model with a constrained A2UI profile

No A2UI dependency was found in the checkout. Base the new profile on the official [A2UI 1.0 protocol](https://a2ui.org/specification/v1.0-a2ui/), [versioned JSON schemas](https://a2ui.org/specification/v1.0/schemas/) and [Basic Catalog guide](https://a2ui.org/specification/v1.0-basic-catalog-implementation-guide/). The following limits and mappings are Agent360 design choices.

Use a tagged text or A2UI value. Preserve legacy strings verbatim as text. Require an accessible, independently authorized plain-text summary for A2UI and explicit permission for lossy fallback. Pin version "1.0" and Basic Catalog ID https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json. Validate both directions against pinned local schemas and the catalog. Treat identifiers as opaque and never download schemas from payloads. Reject unknown versions, catalog changes, remote references, custom components, mixed catalogs, arbitrary calls, raw HTML, external media and full data model submission.

An A2UI surface is a UI region inside one logical delivery. It cannot select a Web or Slack route. Scope it by tenant, application, agent, conversation, delivery ID, recipient or shared audience and surfaceId. Accept one region per message. Enforce byte, depth, component, frame, update-rate and lifetime limits before allocation. Support createSurface with optional initial components, updateComponents, updateDataModel using local @path bindings, and deleteSurface. Apply complete frames to a candidate state, deduplicate ordered sequences and validate before rendering. Buffer unresolved forward references within limits, require a complete acyclic final tree, and invalidate deleted or replaced actions. A deleted region leaves no stale controls. Invalid updates halt the stream. Recovery uses scoped canonical state and sequence checkpoints, never raw partial JSON.

| Basic Catalog subset | Web | Slack |
| --- | --- | --- |
| Card, Column and Row | Native grouped layout preserving reading order | Ordered sections with dividers where useful |
| Text with literal or bounded local data | Escaped accessible text | Escaped plain text section and accessible message summary |
| Button with a registered event and text label | Native keyboard-operable button | Actions block with opaque, scoped callback reference when interactive support exists |

For example, a GTM card shows Acme and a seat count bound to /seats. Web renders a card, updates 12 to 14 in place and offers View details after validation. Slack receives a final section reading Acme · 14 seats plus an authorized button and matching accessible text. Recompute or verify the final alternative against the latest state. On a text-only route use the approved summary only when optional interactions may be omitted. If the button is essential, reject before sending. Never leak protocol JSON, trigger mentions, unfurl links or silently truncate required details. Apply the same conversion per private notification and once for a shared reply.

Validate incoming Web events under the authenticated session and Slack interactions under the verified installation. Resolve opaque references server-side, check actor, audience, revision, expiry and declared input schema and atomically deduplicate actions. Dispatch only registered intents with current grants. A shared button does not authorize everyone to read private details. An action needing private output requires a separately authorized private interaction. Keep approval and tool authorization independent. Studio previews use inert actions and synthetic data.

### Recover notifications independently

Reuse notification route authorization, canonical user links, conversation ownership checks, bounded fan-out and existing delivery classifications. Reject the whole batch before admission on any invalid member or representation. Bind one intent per recipient to a stable item ID, destination, content digest and rendering policy. Resolve each recipient's data independently, never reusing another recipient's UI state or identity. Recheck immediately before sending. After admission preserve successful effects, stop unsent work on cancellation, expose per-child outcomes only to permitted viewers and summarize partial results without leaking identities. Retry eligible children only after their retry window. Require explicit reconciliation for ambiguous effects. Reuse receipts to repair missing history after restart.

## Risks / Trade-offs

- A shared channel can expose private context. Default to unavailable unless the host verifies a shared audience and group-safe generation.
- Content can outgrow a destination's limits. Preflight final payloads and impose stream budgets. Never route elsewhere to work around a limit.
- New definition rows can distort old usage counts. Keep placements separate and test mixed-version servers and clients.
- Durable updates may contain personal information. Apply conversation retention and authorization, keep credentials and callback secrets out of histories, and restrict telemetry to safe identifiers, modes and outcomes.

## Migration Plan

1. Ship additive descriptors, optional checkpoint fields and capability negotiation. Existing registrations keep their IDs, versions and behavior.
2. Enable explicit built-ins in new versioned offline fixtures first. Keep legacy GTM and HR answer helpers available only for recovery. Confirm old approvals resume unchanged.
3. Enable verified transports and renderers independently. Hide unavailable options with an explanation and keep unverified routes disabled. On rollback stop new placements and drain or retain compatible workers for outstanding effects. Never replay a partial built-in through legacy implicit delivery.

## Converter implementation references

Map the validated tree to React elements using [shadcn/ui Card](https://ui.shadcn.com/docs/components/card) and [Button](https://ui.shadcn.com/docs/components/button). Use [static Tailwind class maps](https://tailwindcss.com/docs/detecting-classes-in-source-files) and [mobile-first layouts](https://tailwindcss.com/docs/responsive-design). Keep stable component keys through updates. Reject arbitrary markup and styles.

Compose [Slack Block Kit](https://docs.slack.dev/block-kit/) using plain text [sections](https://docs.slack.dev/reference/block-kit/blocks/section-block/) and [buttons](https://docs.slack.dev/reference/block-kit/block-elements/button-element/) with opaque values. Include all essential information in [top-level accessible text](https://docs.slack.dev/reference/methods/chat.postMessage/). Check limits before dispatch and reject loss of mandatory controls.

### Studio navigation

Combine scoped definitions with grouped placements in stepLibrary. Reuse Collection for both views and use builtin keys in the Steps URL. Resolve the selected definition from the authorized catalog without requesting project component history. Keep preview state local to that selection and discard results after edits.

### One message with two representations

MessageContent contains an ordered a2ui array and a nonempty text string. A final reply includes all validated operations and the final text. Each incremental event carries one operation and a complete replacement text snapshot for that sequence. Literal producers accumulate text. Rich producers supply the current accessible text with each operation. Validate it before exposing the operation and checkpoint the pair atomically. Replay the stored pairs unchanged. A consumer reads either representation without decoding the other. A summary is mandatory even if policy forbids dropping controls.

Each recipient gets the same contract at the authenticated transport boundary. Keep converted ui separate in delivery records and history. Slack projects the pair to native blocks and accessible top-level text in one post. React consumes the tree or text once. Never expose internal routing, tokens or serialized UI in the plain-text version. Delivery receipts and batch reports stay separate from content. Existing implicit replies retain their wire format.

### Example workflow upgrade

Separate generation and delivery. Only addressed turns use Reply. Generation-only CLI and webhook invocations preserve their string results. Pin prior graph definitions by release, workflow and version outside active discovery. Select them from durable receipts, checkpoints or admitted plans and retain the original caller and approval checks. Keyed batches preserve their existing keys, verified recipient routes and concurrency. Notify results include content alongside the classified outcome. Each Notify Group child carries its own content, status and receipt.

### Origin and recipient policy

Store verified visibility in the ingress receipt and invocation. Recheck it against host policy before replay, generation and delivery. The same Reply placement can handle a DM and an approved shared thread. Streaming uses reply and reply_interrupted events on the existing authenticated cursor. Keep historical implicit replies and previously recorded content readable.

The host supplies the authorized Sales roster for a daily digest. Notify Group accepts only those explicit recipient IDs and preflights the whole batch before fan-out. Every recipient receives a separate private root and independent receipt. Existing thread targets are rejected by SDK notification steps. The underlying legacy delivery adapter remains available for historical runs.
