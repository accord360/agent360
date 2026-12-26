# Spec Delta

## ADDED Requirements

### Requirement: Call a selected agent without implicit delivery
The SDK SHALL provide an individually selectable Call Agent step. Each use SHALL bind a named agent, typed request and result, allowed actions, model limits and explicit effect and approval policy. Generation SHALL have no implicit reply or notification.

#### Scenario: Use one step with distinct targets
- **WHEN** GTM and HR select the same SDK operation with different named agents
- **THEN** each resolves the intended agent and its approved profile within the pinned project, preserves independent permissions, validates the result and exposes one shared definition with distinct usage paths
- **AND** an unselected, foreign, wrong-kind or incompatible target or a request exceeding caller grants fails before any model or tool call

#### Scenario: Review before invoking a model
- **WHEN** a GTM generation request requires approval
- **THEN** the model and its tools receive no calls before approval, denial or cancellation terminates safely and resume rechecks authority
- **AND** completed generation alone never sends a message, including on the non-chat webhook path

### Requirement: Treat generation as a recoverable effect
A model-capable call SHALL reject a pure effect declaration. The host SHALL distinguish pre-dispatch failure, known completion and uncertain external outcomes, retaining operation identity, budget, child lineage, validated results and receipts across recovery.

#### Scenario: Recover after completion
- **WHEN** a worker restarts after a recorded generation result but before an authorized subsequent Reply
- **THEN** recovery reuses the same result and tool receipts for the same placement and sends at most one permitted reply, without a second generation or approval

#### Scenario: Resolve uncertainty safely
- **WHEN** a provider may have accepted a request but there is no verifiable result
- **THEN** the run requires reconciliation unless a verified adapter contract safely resolves that same operation, and unsupported retries cannot issue a new call, tool effect or delivery
- **AND** a demonstrably pre-dispatch failure may retry under the original pin, current authorization and remaining limits
