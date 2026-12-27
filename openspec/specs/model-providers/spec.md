# model-providers Specification

## Purpose

Allow applications to exchange text and invoke tools through one provider-independent model contract while adapters isolate external provider protocols and credentials.

## Requirements

### Requirement: One common provider interface
All built-in model providers SHALL implement the same object-safe synchronous public interface. Applications SHALL use common request, response, option and capability types without vendor branches. Core SHALL remain free of provider credentials, HTTP implementations and vendor-specific types.

#### Scenario: Substitute a registered provider
- **WHEN** an application replaces one registered provider with Gemini, Anthropic, OpenAI or Echo and selects a compatible model
- **THEN** the same execution code accepts its normalized responses without importing a vendor protocol

#### Scenario: Third-party implementation
- **WHEN** a custom provider implements the common contract
- **THEN** it remains usable directly and through application registration without inheriting a concrete HTTP adapter

### Requirement: Consistent common properties
Requests SHALL expose model, ordered messages, tool definitions, output-token limit, optional temperature, optional top-p, stop sequences and tool choice through common typed properties. Provider descriptors SHALL identify the provider and conservatively describe supported features. Unsupported explicit options and invalid common values SHALL fail before transmission rather than be silently dropped.

#### Scenario: Shared options
- **WHEN** equivalent supported generation options are supplied to each adapter
- **THEN** each maps their meaning to its native protocol while preserving the selected model

#### Scenario: Unsupported model feature
- **WHEN** a selected model or adapter is known not to support a requested option
- **THEN** completion returns an unsupported-feature error before sending HTTP

### Requirement: Lossless supported model turns
Responses SHALL represent ordered text and tool-call content, stable call IDs, model identity, optional token usage, normalized finish reasons and namespaced opaque continuation metadata. Tool arguments SHALL be JSON objects. Tool results SHALL correlate by call ID. Missing usage SHALL remain unknown. Unsupported content and malformed, truncated, blocked or refused completions SHALL never be represented as successful final answers or executable calls.

#### Scenario: Mixed content and multiple calls
- **WHEN** a successful provider response includes text and two calls to the same tool
- **THEN** all supported content is retained in order and each call has a distinct ID for returning results

#### Scenario: Preserve continuation data
- **WHEN** a provider requires signed or opaque response context for the next tool round
- **THEN** that context survives response-to-history conversion and returns only to its owning adapter

#### Scenario: Invalid completion
- **WHEN** an adapter receives invalid arguments, duplicate call IDs, incomplete content or an unsuccessful finish reason
- **THEN** it returns a classified error without authorizing tool execution

### Requirement: Three native adapters
Agent360 SHALL provide Gemini Developer API, Anthropic Messages and OpenAI Chat Completions adapters in its existing providers package. Each SHALL translate system instructions, text, tool schemas, calls and results using its native protocol behind the common interface. No adapter SHALL execute application tools itself or promise full vendor feature coverage.

#### Scenario: Text and tool round trips
- **WHEN** offline protocol fixtures provide a text answer or a tool request followed by a final answer for each adapter
- **THEN** each completes the same common contract round trip with its required native authentication and message structure

#### Scenario: Unsupported protocol content
- **WHEN** a response contains an unsupported hosted-tool or multimodal content block
- **THEN** the adapter returns an unsupported-content error instead of silently dropping it

### Requirement: Out-of-band credentials and bounded transport
Adapters SHALL receive credentials outside model requests, redact secrets in debug and errors, validate endpoint configuration, disable redirects, bound response size and enforce finite request timeouts. Production endpoints SHALL require HTTPS; explicit loopback HTTP SHALL support offline tests. Automatic retries SHALL be disabled in this change.

#### Scenario: Invalid credentials or redirect
- **WHEN** a credential is empty or invalid for a header, or an endpoint redirects
- **THEN** configuration or completion fails without exposing the credential or forwarding it to a redirect target

#### Scenario: HTTP failures
- **WHEN** a mock server returns authentication failure, rate limiting, server failure, invalid JSON, oversized content or exceeds the timeout
- **THEN** the adapter returns a classified safe error including HTTP status when available, and performs no automatic retry

### Requirement: Controlled extensions
Provider-specific options and continuation data SHALL be namespaced and validated by the owning adapter. Extensions SHALL NOT override credentials, model, messages, tools, streaming mode or common options. Cross-provider continuation metadata SHALL be rejected.

#### Scenario: Conflicting extension
- **WHEN** an extension attempts to replace the model or authentication settings
- **THEN** the adapter rejects the request before network transmission

### Requirement: Offline acceptance and accurate coverage
Provider acceptance SHALL use deterministic local HTTP fixtures and common contract tests without real credentials or paid API calls. Documentation SHALL identify supported APIs, common properties, source migration and deferred capabilities without claiming live vendor conformance.

#### Scenario: Credential-free validation
- **WHEN** the provider and workspace test suites run without provider environment variables
- **THEN** all required adapter tests and the Echo demo run without contacting vendor services

### Requirement: Model-specific thinking and effort controls
Common options SHALL expose optional reasoning effort and distinct thinking mode, level or budget. Omission SHALL preserve native defaults. Adapters SHALL expose conservative model-specific support and validate explicit controls and incompatible combinations before transmission. Adapters SHALL NOT equate effort with a numeric budget or expose private thinking as final text.

#### Scenario: Native reasoning mapping
- **WHEN** a request configures a supported model-native effort or thinking setting
- **THEN** the owning adapter maps it to the correct native control and preserves its meaning without numeric cross-provider conversion

#### Scenario: Incompatible inference settings
- **WHEN** a request supplies an unsupported level, unknown model reasoning profile, invalid budget or incompatible sampling/tool choice
- **THEN** the adapter returns a classified validation error before sending HTTP instead of dropping or approximating the setting

#### Scenario: Omitted inference configuration
- **WHEN** no thinking or effort option is provided
- **THEN** the adapter leaves native inference defaults in force and excludes opaque thinking content from final text

### Requirement: Runnable low-cost Gemini configuration
The GTM/HR application SHALL provide a real Gemini configuration using the common provider interface and a documented stable low-cost tool-capable model. Normal Cargo and Compose execution including CLI, API and demo SHALL use live Gemini. Simulated GTM and HR responses SHALL be confined to tests. Echo and unrelated projects SHALL retain independent provider choices. Model overrides and output/call bounds SHALL be documented without implying a monetary budget.

#### Scenario: Gemini selection
- **WHEN** Gemini is selected with a validly formatted key and no model override
- **THEN** GTM and HR register Gemini with the documented Flash-Lite model, minimal thinking and bounded output/model calls without making a call during configuration

#### Scenario: Missing key or offline selection
- **WHEN** live startup lacks a nonblank GEMINI_API_KEY
- **THEN** it fails before serving or dispatch with setup guidance naming GEMINI_API_KEY and no secret value or fallback

#### Scenario: Reject simulated runs
- **WHEN** an operator selects AGENT360_EXAMPLE_MODEL_PROVIDER=fixture
- **THEN** normal startup rejects the selection with migration guidance

#### Scenario: Offline tests
- **WHEN** tests inject deterministic GTM and HR models
- **THEN** neither credentials nor network calls are required

#### Scenario: Select the shared Flash-Lite profile
- **WHEN** the project builds either agent
- **THEN** its primary model choice is flash-lite with the default gemini-3.5-flash-lite model, with test doubles selected only for offline tests

### Requirement: Bedrock Runtime Chat Completions

Agent360 SHALL support Amazon Bedrock alongside OpenAI, Anthropic and Gemini.
Bedrock SHALL use bearer authentication with a Bedrock API key, retain the
caller’s model ID and expose the shared text, tool and error contracts.

#### Scenario: Regional request
- **WHEN** the host selects Bedrock in us-east-1 with a compatible model
- **THEN** requests use https://bedrock-runtime.us-east-1.amazonaws.com/openai/v1/chat/completions with the key in the authorization header and the unchanged model ID in the body

#### Scenario: Invalid region
- **WHEN** the host supplies an empty region or one containing a host or path separator
- **THEN** configuration fails before any network call

#### Scenario: Tool history
- **WHEN** a Bedrock response requests multiple tools and the application returns their results
- **THEN** the next request preserves each call ID and its matching result and the final text is available through the common interface

### Requirement: Application-defined Chat Completions endpoints

Applications SHALL be able to register a named bearer-authenticated Chat
Completions endpoint using a trusted versioned API root and the shared bounded
transport. Applications SHALL be able to do this without a library release.

#### Scenario: Gateway with a path prefix
- **WHEN** an application supplies a custom provider ID and a root ending in /api/v1
- **THEN** the request targets /api/v1/chat/completions and preserves the model ID, and provider errors identify the configured gateway without disclosing the key

#### Scenario: Unsupported reasoning controls
- **WHEN** a compatible endpoint or Bedrock receives explicit reasoning effort or thinking settings
- **THEN** completion fails with an unsupported-feature error before sending a request

#### Scenario: Reserved identity
- **WHEN** a custom endpoint or callback uses an empty ID or the ID of a built-in provider or Echo
- **THEN** registration configuration fails without invoking the client

### Requirement: Callback-based provider authoring

Applications SHALL be able to supply a synchronous completion callback and
declared capabilities through the common provider interface. The wrapper SHALL
validate requests and responses and attribute failures to the declared ID.

#### Scenario: Text client registered with an agent
- **WHEN** a text-only callback receives a valid request through a registered agent
- **THEN** the callback receives the requested model and conversation and its valid response reaches the caller

#### Scenario: Undeclared capability
- **WHEN** a request supplies tools to a text-only callback or uses an undeclared generation option
- **THEN** the wrapper rejects the request before invoking the callback

#### Scenario: Invalid response
- **WHEN** a callback returns a malformed model response or a tool call without tool support
- **THEN** the wrapper rejects the response before any application tool executes

#### Scenario: Cancellation at callback boundaries
- **WHEN** execution is cancelled before invocation or the deadline expires during the callback
- **THEN** the wrapper skips an already cancelled call or discards the late result and returns the corresponding control error

### Requirement: Operation negotiation
The system SHALL resolve model-specific input, tool, streaming and structured output support against versioned adapter evidence.

#### Scenario: A chat model lacks a required image option
- **WHEN** a chat model lacks a required image option
- **THEN** the request fails as unsupported before transport

### Requirement: Native provider deltas
The system SHALL deliver bounded text and structured deltas in order and validate complete tool batches before dispatch.

#### Scenario: A stream is cancelled midway through a tool argument
- **WHEN** a stream is cancelled midway through a tool argument
- **THEN** the consumer sees cancellation and the incomplete call never executes

#### Scenario: Native provider deltas succeeds
- **WHEN** an authorized provider sends a complete validated tool call in three fragments
- **THEN** the agent assembles one call and emits one correlated completion
