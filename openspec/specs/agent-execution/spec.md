# agent-execution Specification

## Purpose

Let developers choose the first-party agent execution or author an independent agent execution
while sharing public model/tool primitives and local runtime lifecycle recording.

## Requirements

### Requirement: AgentLoop-independent authoring foundation
The public foundation SHALL expose message, model, tool, typed-tool and execution
contracts without requiring the default agent execution or SDK.

#### Scenario: Independent tool execution
- **WHEN** an independently authored executor uses a provider and typed tool through the foundation
- **THEN** it can execute directly without default agent execution or SDK configuration

#### Scenario: Invalid typed input
- **WHEN** a typed tool receives JSON that cannot deserialize into its declared input
- **THEN** it returns an error before invoking application code

### Requirement: Common runtime execution
The local runtime SHALL accept any executor using the public synchronous
execution contract and record queued, running and terminal lifecycle events.

#### Scenario: Either agent execution succeeds
- **WHEN** a default or independent executor returns an output for a new run ID
- **THEN** the runtime records the same output with succeeded status and sequences 1, 2 and 3 for queued, running and succeeded

#### Scenario: Independent executor fails
- **WHEN** an independent executor returns an error
- **THEN** the runtime records failed status and the error with no successful output

#### Scenario: Duplicate run ID
- **WHEN** a run ID already exists in storage
- **THEN** runtime creation fails without executing the supplied executor again

### Requirement: Default agent execution remains available
The convenience SDK SHALL expose default agent authoring and typed tools, and
the default agent execution SHALL preserve its bounded model/tool loop behavior.
It SHALL consume the common provider response, validate each full tool batch before
invocation, execute valid calls sequentially and preserve correlated results and
opaque continuation data in subsequent model requests.

#### Scenario: Existing CLI demo
- **WHEN** the CLI demo is run with a message
- **THEN** it invokes the echo tool and prints the same successful run snapshot format and lifecycle events

#### Scenario: Exhausted budget
- **WHEN** the default agent has no model calls remaining
- **THEN** execution returns a model call limit error, which the runtime records as a failed run

#### Scenario: Multiple calls to the same tool
- **WHEN** a model turn proposes two valid calls with distinct IDs
- **THEN** both execute sequentially in response order and their results retain their original IDs in model history and execution reports

#### Scenario: Invalid later call
- **WHEN** any call in a proposed batch has an unknown tool, duplicate ID or malformed typed arguments
- **THEN** execution fails before invoking any tool in that batch

#### Scenario: Tool failure after an earlier effect
- **WHEN** a validated batch starts executing and a tool invocation fails
- **THEN** execution records completed and failed exchanges, stops before later calls and returns failure without retrying earlier effects

#### Scenario: Mixed text and tool calls
- **WHEN** a successful response contains text and tool calls
- **THEN** the loop retains that assistant turn, executes the calls and continues within its existing model-call budget rather than returning the intermediate text as a final answer

### Requirement: Shared model response consumers
Direct workflow model tasks and model-based routing SHALL consume the same normalized provider contract as agent execution. Routing SHALL accept only successful final text and reject tool calls, blocked, truncated or malformed responses before dispatch. Workflow model tasks SHALL return the documented normalized response without implicitly executing tools.

#### Scenario: Router receives a tool call
- **WHEN** a routing completion proposes a tool call instead of final selection text
- **THEN** routing fails without executing tools or dispatching a selected agent

#### Scenario: Direct model task
- **WHEN** a workflow model task completes successfully through any registered adapter
- **THEN** its serialized result uses the same normalized response shape and retains available usage and finish information

### Requirement: Truthful user-visible lifecycle progress
The main agent loop SHALL emit ordered provider-independent lifecycle status for model work, named tool execution, response preparation and terminal outcomes through an optional observer. Status SHALL exclude private reasoning, opaque continuation data, prompts, tool arguments/results and raw errors. Status transport failures SHALL NOT cause tool replay or alter execution results.

#### Scenario: Tool round trip
- **WHEN** an agent requests a registered tool and then returns an answer
- **THEN** observers receive tool-start and tool-success before response preparation and completion, without tool payloads in status

#### Scenario: Failed tool
- **WHEN** a tool invocation fails
- **THEN** observers receive tool-failure and failed-loop status without the raw tool error and no later tool executes

### Requirement: Native surface activity indicators
Slack chat SHALL render new-request activity using native thinking/loading status and deliver the final answer as a separate normal message. It SHALL clear loading on success, failure and approval pause. Existing persisted message-mode requests SHALL finish using their original presentation. CLI execution SHALL write status separately from final stdout; web SSE SHALL expose explicit active state. All surfaces SHALL consume the common safe lifecycle contract without exposing private reasoning.

#### Scenario: Successful Slack chat
- **WHEN** a Slack agent completes after emitting several status events
- **THEN** native status reflects actual phases, unchanged labels are coalesced, a normal final answer is delivered idempotently, and the loading indicator is cleared

#### Scenario: Failed or paused Slack chat
- **WHEN** execution fails or waits for approval after showing progress
- **THEN** the native loading indicator is cleared, failure or approval is delivered by the ordinary durable path, and known rate-limited cleanup remains pending for retry without tool replay

#### Scenario: CLI and web activity
- **WHEN** a main agent executes through CLI or live web chat
- **THEN** CLI status uses stderr separately from stdout and web frames include activity state, with terminal result/error clearing the client indicator

### Requirement: Native Agent manifest
The authenticated manifest endpoint SHALL describe Slack's current Agent messaging experience, required scopes and supported message events using registered agent metadata and configured transport. It SHALL NOT advertise unimplemented task or cancellation behavior.

#### Scenario: Socket manifest export
- **WHEN** an authorized client fetches a configured agent's Socket Mode manifest
- **THEN** it includes agent_view, required agent/chat/message scopes, message.im and Socket Mode without an HTTP event callback

### Requirement: Live API progress is separate from final content
Live chat SSE SHALL expose scoped ordered status frames separately from final assistant content and existing execution events. Status SHALL arrive while a model call is pending. Status sequencing SHALL be request-local, with explicit gaps on bounded-queue overflow; durable replay cursors SHALL retain their existing meaning.

#### Scenario: Slow model
- **WHEN** a model completion is blocked while a live chat request runs
- **THEN** the client receives a working status before the model finishes and receives final result after pending statuses

#### Scenario: Replay and disconnect
- **WHEN** a client replays durable events or disconnects during execution
- **THEN** status is not falsely replayed as durable history and disconnect does not cancel the agent

### Requirement: Bounded turn outcomes
The system SHALL enforce shared deadlines and call budgets across model and tool steps and return typed finish reasons and validated output.

#### Scenario: A tool consumes the remaining turn budget
- **WHEN** a tool consumes the remaining turn budget
- **THEN** the result reports budget exhaustion without another model request

### Requirement: Authorized tool receipts
The system SHALL check allowlists, batch identifiers, schemas and required argument-bound approvals before effects and validate outputs before reuse.

#### Scenario: Approved arguments change before dispatch
- **WHEN** approved arguments change before dispatch
- **THEN** the old approval cannot authorize the call and no batch effect starts

### Requirement: Bounded handoffs
The system SHALL intersect child authority and remaining budget with the parent and propagate cancellation through the delegation chain.

#### Scenario: The requested child would create a delegation cycle
- **WHEN** the requested child would create a delegation cycle
- **THEN** the supervisor rejects the handoff before allocating work
