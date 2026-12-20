# Spec Delta

## ADDED Requirements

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
