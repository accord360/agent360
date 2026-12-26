# Spec Delta

## ADDED Requirements

### Requirement: Keep one concise GTM inventory
GTM SHALL explicitly select SDK and project declarations in one project file. Its sole associations SHALL be inline named trigger and workflow pairs. Agents SHALL name their channels, tools, memory, processors and profiles. Channels SHALL own transport settings. Workflow sources SHALL own placements. A project SHALL need neither an application assembly file nor a second module inventory.

#### Scenario: Review the entire GTM selection
- **WHEN** a developer inspects the project entry point
- **THEN** it contains only necessary imports and declaration framing, named selections and inline pairs, with no settings overrides, runtime conditions, loaders, configuration closures, role conversions, handlers or channel bindings
- **AND** no separate triggered workflow folder, editable destination file or reverse registration is needed and selection alone enables no listener, delivery, store provisioning or grants

#### Scenario: Select Slack once
- **WHEN** GTM references the explicitly selected Slack channel
- **THEN** the channel supplies its typed incoming message event and supports an explicit channel-local override using the selected user message type without a second Slack-specific preset
- **AND** incompatible event kinds fail validation, metadata retains each authorized usage path and no connection, grant, listener, reply or delivery occurs without independent verified activation

#### Scenario: Distinguish a trigger from its workflow destination
- **WHEN** an author explicitly selects the SDK CRON, WEBHOOK, USER_MESSAGE and USER_ACTION types, then selects named uses of the required types
- **THEN** the configured trigger owns schedule or verification settings and has no workflow destination without a `triggered_workflow(name => workflow)` pair
- **AND** a standalone `trigger(name)` cannot accept a workflow destination and selection alone activates no listener or grant

#### Scenario: Require all selections before wiring
- **WHEN** Daily Capacity references CRON and multiple independent named triggers reference WEBHOOK
- **THEN** each pair requires both a selected configured trigger and workflow plus a selected underlying SDK type, preserving each trigger's distinct settings and identity
- **AND** a missing or incompatible type, raw type used as an endpoint, missing configured use or unselected destination fails without installation or execution, including channel use without USER_MESSAGE

#### Scenario: Preserve all four existing routes
- **WHEN** the migrated project resolves daily-capacity, gtm-webhook, lead-import and discount-request
- **THEN** their destinations are capacity-plan, gtm-flow, lead-audit and discount-review respectively with existing trigger filters, identities, connection choices, durable routing keys and approval checks intact
- **AND** the opt-in notification webhook and channel messages keep their independent semantics without additional workflow pairs

#### Scenario: Reject unsafe associations before activation
- **WHEN** an endpoint is missing, unselected, wrong-kind, outside the project, input-incompatible or ambiguous, or a pair duplicates or conflicts with another active mapping
- **THEN** build reports the owning declaration and invalid reference without activating any listener or changing a release
- **AND** distinct compatible triggers can still use the same workflow with independent subject and connection policies

### Requirement: Teach agent behavior in one place
Each GTM example agent SHALL have one named declaration with its prompt, permitted capabilities and profile references. The optional typed handler SHALL express agent-specific behavior. Channel configuration, workflow-specific decisions and reusable processor hooks SHALL each have one clear owner.

#### Scenario: Compare GTM and HR
- **WHEN** authors inspect both agents and the selected channels
- **THEN** GTM opts into Slack and Web and its qualification tool and handler, HR uses the default model path with Web alone and no placeholder handler, and both retain model budgets and independent memory
- **AND** Slack installation, verified event rules, private reply restrictions and the offline-only exception remain outside the agent body

#### Scenario: Use only proven qualification results
- **WHEN** the authorized intake binding passes its recorded assessment to sales review
- **THEN** the review consumes one verified result without invoking the qualifier again, keeps any approval requirement and preserves the result on resume
- **AND** caller text, matching step names, a disabled tool, forged payloads or a copied result from another run, subject, placement or release cannot prove provenance

#### Scenario: Keep follow-ups specific
- **WHEN** a user asks about the verified assessment in the same authorized conversation
- **THEN** the agent can answer without asking for known inputs or qualifying again, and normal messages still reach the guarded model
- **AND** changed or ambiguous facts require fresh validation or clarification and a processor cannot bypass the handler's scope, cancellation or tool policy

### Requirement: Keep orchestration legible in the project
Example workflows SHALL own business transitions with public typed operations. Ordinary project files SHALL omit generic node builders, transport loops, raw engine adapters and retired graph implementations. A new project SHALL require no reporting, sandbox or legacy boilerplate.

#### Scenario: Preserve branching and approvals
- **WHEN** the migrated lead intake takes each outcome and Discount Review receives 10, 11 and invalid percentages
- **THEN** nurture and approved sales paths retain their original behavior, only the higher valid discount needs review and invalid input fails before approval or delivery

#### Scenario: Preserve parallel and iterative semantics
- **WHEN** Demo Follow Up joins out-of-order completions, Batch Follow Up runs child plans, Lead Audit sees partial failures and Capacity Plan computes its range
- **THEN** named joins, ordered results, concurrency, error collection, review points and execution bounds match the prior graphs, including empty and maximum-size cases

#### Scenario: Preserve report and trigger boundaries
- **WHEN** a developer enables the report and inspects the schedule, webhook definitions and source-managed routes
- **THEN** only the explicit report path can persist and render, a repeat cannot duplicate rows, and trigger identity, reviewed filters, time zone, destinations and authentication checks remain effective
- **AND** retired, unsigned where signatures are required, invalid or unauthorized events cannot start work

#### Scenario: Upgrade with pending work
- **WHEN** a previously admitted workflow, tool receipt, iteration or approval resumes after migration or rollback
- **THEN** its matching historical graph, subject, policy checks and outstanding work remain available from equivalent migrated state or a retained pinned release without offering retired implementations to new runs
- **AND** unavailable history stops safely without substituting a new definition

### Requirement: Remove superseded authoring paths safely
The SDK and example release SHALL eliminate verified unused code, aliases, stale metadata, fixtures and instructions. Required contracts and state SHALL migrate to canonical representations before retirement. An unverified consumer or unsafe conversion SHALL block removal with an actionable reason.

#### Scenario: Classify before deleting
- **WHEN** the release audit examines an old export, loader, answer adapter or notification graph
- **THEN** it checks source, generated references, downstream examples, public commitments, retained deployments, approvals, checkpoints and receipts before recording deletion or a migration with an exit condition
- **AND** a clean build cannot discover deleted definitions, stale source links, unused fixtures or superseded instructions

#### Scenario: Resume and roll back a populated upgrade
- **WHEN** an interrupted conversion is repeated on stored historic and current work, including a pending approval and a partially delivered group
- **THEN** validated conversions preserve original evidence, identities, authority boundaries, ordering, child and receipt keys and enable one safe continuation without duplicate effects
- **AND** unsupported records remain intact, block unsafe cutover and identify affected versions for recovery from the verified backup or original release

#### Scenario: End a public transition
- **WHEN** the declared breaking version removes superseded public imports
- **THEN** the supported migration example compiles on the replacement API with equivalent behavior and the release report lists every removal and remaining blocker without retaining parallel implementations
