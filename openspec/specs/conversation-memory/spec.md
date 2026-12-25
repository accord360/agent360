# conversation-memory Specification

## Purpose

Define the scoped conversation memory behavior of the agreed Agent360 application architecture.

## Requirements

### Requirement: Conversation scope
Conversations SHALL be scoped to application and verified caller, retain default target and resolved per-message target, and record actual authors and delegation links.

#### Scenario: Independent specialist history
- **WHEN** a supervisor delegates selected context to Sales
- **THEN** Sales does not implicitly receive other agents memory and returned messages retain actual author

### Requirement: Agent execution policy
The same agent definition SHALL support direct main-agent turns and allowed delegation, bounded model/tool loops, explicit graph loops and allowed-target single-model routing.

#### Scenario: Restricted routing
- **WHEN** a router selects an unregistered or disallowed target
- **THEN** dispatch rejects the selection

### Requirement: Separate memory capability
Agent memory policies SHALL distinguish short-term conversation history and optional long-term scoped memory with retention, retrieval and write policy, separate from execution checkpoints.

#### Scenario: Memory service
- **WHEN** an app supplies a separate memory backend
- **THEN** execution storage does not silently become shared specialist memory

### Requirement: Canonical runtime users
Runtime storage SHALL persist a minimal application-scoped user keyed by a stable verified host principal. Authentication and business profiles SHALL remain host/IdP responsibilities. Recorded ingress, runs and user-authored messages SHALL retain canonical user references; direct local execution SHALL remain possible without a user account.

#### Scenario: User survives reopen
- **WHEN** the same verified application principal dispatches after reopening runtime storage
- **THEN** its canonical runtime user ID is unchanged and another application has a separate user scope

### Requirement: Explicit verified surface-account links
Surface identity bindings SHALL be scoped by application, named surface, provider installation/workspace/account ID and external user ID. Only trusted host code that verified both identities SHALL bind them. Conflicting bindings SHALL be rejected without reassignment or merging by email, display name or body assertions. Identity links SHALL remain distinct from conversation-thread mappings and triggered workflows.

#### Scenario: Conflicting account link
- **WHEN** a verified caller attempts to bind a surface account already linked to another runtime user
- **THEN** the operation fails and the original mapping remains intact across reopen

#### Scenario: Scoped external identity
- **WHEN** the same external user ID occurs in two installations or applications
- **THEN** their mappings resolve independently without a scope collision

### Requirement: Ordered structured short-term tool history
Agent conversation context SHALL retain structured ordered messages and tool call/result pairs scoped to the verified caller, conversation and agent. Trimming SHALL preserve each pair as one item. Developer retention/redaction controls SHALL govern stored tool arguments and results. Raw trace dumps and internal chain-of-thought SHALL not be inserted into conversation memory.

#### Scenario: Later turn recalls a tool result
- **WHEN** an agent receives a later turn after a tool invocation in the same scoped conversation
- **THEN** selected context contains the earlier call and its result together, while another agent or caller does not inherit that private tool history

#### Scenario: Redacted tool history
- **WHEN** the application disables argument/result retention or supplies a tool-history redactor
- **THEN** subsequent conversation context contains only the permitted structured data

### Requirement: Developer-selected long-term writes
Long-term memory writes SHALL be off by default. The SDK SHALL expose an explicit persist operation usable by trusted host code or a deliberately selected workflow step, including after an approval. Any automatic write policy SHALL require explicit developer opt-in rather than copying every reply by default.

#### Scenario: No implicit write
- **WHEN** an agent replies without a selected persistence operation or enabled write policy
- **THEN** no long-term memory entry is created

#### Scenario: Selected fact after approval
- **WHEN** a developer's workflow reaches an approved memory-persist step with a selected fact
- **THEN** only that selected fact is written to the configured agent/caller memory scope

### Requirement: Replyable notification conversations
Confirmed proactive notifications SHALL be recorded once as agent-authored canonical conversation messages with delivery/run provenance. Their surface thread links MUST persist so a verified recipient reply in that thread continues the same agent conversation with notification context. Other recipients MUST NOT access its history.

#### Scenario: Reply after new notification and restart
- **WHEN** the recipient replies in a successfully delivered new notification thread after application restart
- **THEN** dispatch selects the same canonical conversation and the agent receives the notification as prior context

#### Scenario: Existing conversation notification
- **WHEN** a notification is delivered to an existing conversation
- **THEN** its history retains earlier messages, adds the notification once and remains usable for subsequent replies

#### Scenario: Another member selects the notification conversation
- **WHEN** a different caller attempts to select the recipient's notification conversation
- **THEN** access is denied without disclosing history

### Requirement: Structured working memory
The system SHALL version scoped working facts and enforce explicit write, edit, retention and deletion policies independently of message history.

#### Scenario: A user deletes a fact referenced by a derived thread
- **WHEN** a user deletes a fact referenced by a derived thread
- **THEN** subsequent recall excludes that fact in both scopes
