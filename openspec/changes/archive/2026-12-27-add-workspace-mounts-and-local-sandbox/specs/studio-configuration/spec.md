# Spec Delta

## ADDED Requirements

### Requirement: Explain workspace access at the consumer
Studio and CLI SHALL present the authorized workspace, Sandbox, mount modes, effective tools, visibility to commands and capability restrictions for an agent or workflow step. Source inspection SHALL distinguish selected, requested, granted and deployed state without disclosing hidden resources.

#### Scenario: Compare tools with command visibility
- **WHEN** an editor inspects a consumer with three mounts and only a staged input for execution
- **THEN** the editor can tell which virtual paths are visible to tools, which files reach commands and which changes require review
- **AND** LocalSandbox displays a host-permission warning, unsupported capabilities have actionable reasons and an inaccessible sibling remains hidden

#### Scenario: Review the owner
- **WHEN** a publisher proposes a change to a shared mount, tool policy or execution provider
- **THEN** the review names authorized affected uses, opens the owning file and compares reviewed and running revisions
- **AND** missing permissions prevent review or application, a protected field stays read-only, and a draft never changes a running job or a deployed binding

#### Scenario: Navigate with limited space
- **WHEN** an operator opens the workspace details from an agent or workflow step using a keyboard or narrow viewport
- **THEN** loading, unavailable, empty and denied states are distinguishable, focus returns to the opening control on close and no global inventory is required

### Requirement: Protect tests and diagnostics
Studio tests SHALL use private fixtures by default and require separate operation-specific authorization for real execution. Diagnostic evidence SHALL correlate the consumer and operation with the pinned workspace and result while excluding sensitive content.

#### Scenario: Inspect a denied or timed-out command
- **WHEN** an operator follows a test reply to its run
- **THEN** authorized evidence identifies the affected step, adapter class, duration, byte counts and terminal reason without raw command arguments, host paths, credentials, files, streams, screenshots or keystrokes
- **AND** ordinary counters use bounded dimensions and no user, path, run or command labels

#### Scenario: Refuse stale consent
- **WHEN** Playground compares two drafts or a confirmed command changes scope, inputs, mount revision or adapter
- **THEN** each comparison uses an isolated fixture and stale confirmation cannot open the host, use a live desktop, publish artifacts or write into a checkout
