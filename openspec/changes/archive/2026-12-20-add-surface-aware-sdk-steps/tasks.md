# Tasks

## 1. SDK definitions and registration

- [x] 1.1 Define portable text, A2UI, addressed notice, reply mode, receipt and batch report contracts. Test typed roundtrips, legacy strings and invalid audience or recipient shapes.
- [x] 1.2 Export all three typed built-in constructors and String conversion through agent360-sdk. Compile a public SDK-only example composing each with WorkflowBuilder without project-defined step implementations.
- [x] 1.3 Register versioned SDK definitions independently of placements. Verify exactly three definitions at zero usage, stable identity across workflows and rejection of spoofed origins and reserved IDs.
- [x] 1.4 Validate effects, terminal reply paths, typed inputs and bindings. Add negative compilation or assembly tests and document the three SDK examples in docs/AUTHORING.md.

## 2. Content validation and conversion

- [x] 2.1 Define the public SurfaceConverter interface and verify paired A2UI and plain-text step and stream output, including literal text normalization. Pin official A2UI 1.0 message and Basic Catalog schemas locally and document the supported subset and limits. Run offline positive and negative fixtures including unknown versions, catalog mixing, unsafe calls, remote references and resource limits.
- [x] 2.2 Implement per-delivery UI state and ordered complete-frame processing. Test initial trees, forward references, cycles, local data updates, replay, sequence gaps, deletion and cross-recipient isolation.
- [x] 2.3 Ship a replaceable React Web chat with shadcn/ui and Tailwind CSS converter and render native Web layouts, accessible text and keyboard-operable controls. Test shadcn/ui Card and Button, static Tailwind CSS utilities, narrow layouts, escaping, focus, bounded updates, stale controls and approved text-only fallback.
- [x] 2.4 Ship a replaceable Slack Block Kit converter and convert validated cards to Slack blocks and accessible summaries. Snapshot final payloads for interactive and text-only destinations, excessive size, unwanted mentions and missing mandatory actions.
- [x] 2.5 Authorize Web and Slack callbacks through registered events. Test wrong actors, forged requests, revoked grants, stale UI revisions, repeated clicks, expired references and attempts to bypass approval.

## 3. Origin-bound replies and streaming

- [x] 3.1 Persist trusted reply references and validate audience policy before generation and delivery. Test concurrent Web and Slack DM turns, approved Slack threads, missing origins, HR Slack denial and shared-memory isolation.
- [x] 3.2 Implement Reply over the existing reply transports. Verify exactly one logical reply and history entry across explicit delivery, duplicate ingress, approval resume and both Slack ingress modes.
- [x] 3.3 Negotiate Auto, FinalOnly and StreamRequired per producer, client, content and surface. Test JSON-only clients, synchronous providers, Slack progress and execution event replay as final-only cases.
- [x] 3.4 Implement authenticated incremental Web delivery with a deterministic streaming SDK fixture. Assert text and A2UI arrive before producer completion and that the one Reply definition work on compatible private and shared test transports.
- [x] 3.5 Exercise cursor replay, disconnect, cancellation, invalid frames, backpressure and restart after partial output. Verify no duplicate final post and document interruption and reconciliation behavior.

## 4. Proactive notifications

- [x] 4.1 Implement Notify on registered notification routes. Test rejection of existing Slack threads, new DM roots, initiating principal preservation and unavailable Web sinks with offline receipts.
- [x] 4.2 Implement Notify Group with bounded per-recipient children and whole-batch preflight. Verify zero sends for invalid second members, duplicate recipients, tenant mismatches, unsupported content and missing links.
- [x] 4.3 Persist per-child identities, outcomes and receipts. Inject mixed success, rate limits, revoked access, permanent rejection, cancellation and uncertain results. Verify selective retry, history repair, conflict detection and no duplicate sends.
- [x] 4.4 Document proactive versus reply workflows and exercise the examples with authenticated webhook and simulated cron fixtures using only test recipients.

## 5. Studio discovery and inspection

- [x] 5.1 Expose scoped SDK definitions, capability reasons and usage links through admin APIs. Test zero-use discovery, filtered registrations, same-named project steps and older servers without metadata.
- [x] 5.2 Add visible Built-in labels, filtering, details and workflow selection. Verify keyboard discovery of Stream Reply, the three names, versioned usages, disabled reasons and absence of SDK source editing.
- [x] 5.3 Add text and A2UI editors and inert Web and Slack previews. Test supported and unsupported renderings, required actions and per-destination fallback without network delivery or production history changes.
- [x] 5.4 Show requested and effective format and mode, audience, interruption and authorized child outcomes. Test redaction across roles and tenants and update docs/STUDIO.md with the capability matrix.

## 6. Cross-layer acceptance

- [x] 6.1 Test converter selection, customization and replacement without changing canonical output or routing. Run a clean SDK consumer with no custom messaging handlers. Verify all three built-ins from registration through Studio discovery, composition, execution and scoped run inspection.
- [x] 6.2 Exercise the same Acme card and plain text across all three steps on offline Web and Slack fixtures. Compare incremental 12-to-14 seat updates with the final Slack summary, action isolation, required-stream rejection and safe fallback.
- [x] 6.3 Reopen legacy GTM and HR checkpoints and verify implicit replies, approvals, custom answer IDs, Slack progress and existing notification batches remain compatible. Run locked Rust tests, Studio checks and strict OpenSpec validation.

## 7. Integrated Studio steps

- [x] 7.1 Integrate SDK definitions into list, grid, counts, sort, filters and search with icons and badges. Verify deduplication, legacy catalogs and workflow choices.
- [x] 7.2 Open read-only navigable details with readable metadata and isolated previews. Check desktop, narrow layouts, keyboard navigation, Studio build and live standalone behavior.

## 8. Paired A2UI and text

- [x] 8.1 Update public contracts, authoring examples, reply and notification transport and history to carry both representations together while retaining converter choice and action policy.
- [x] 8.2 Verify cumulative text, rich updates, replay, invalid summaries and completion for both streaming reply variants and verify HTTP, Slack, Web and group delivery paths with no duplicate sends.
- [x] 8.3 Run formatting, locked Rust checks, Studio checks and strict OpenSpec validation.

## 9. Shared example delivery

- [x] 9.1 Migrate GTM and HR to Generate Response and SDK Reply, preserve generation-only callers and prove approval, history and previous release recovery.
- [x] 9.2 Migrate compatible notification paths with keyed inputs, per-recipient results, bounded fan-out and retry safety. Verify active Studio usage and end-to-end behavior.

## 10. Conversation visibility and proactive delivery

- [x] 10.1 Expose exactly Reply, Notify and Notify Group across SDK, API, Studio, examples and documentation. Stream Reply is a mode. Keep legacy runs readable.
- [x] 10.2 Verify one Reply handles private and authorized shared origins with visibility pinned across replay and approval, shared memory isolation, and paired streaming output.
- [x] 10.3 Require new private conversations for authorized recipients, reject existing targets, test selected-only digest fan-out, and validate the workspace and Studio.
