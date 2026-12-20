# Tasks

## 1. Provider APIs

- [x] 1.1 Add BedrockProvider with regional URL validation, API-key authentication and an override for trusted transport configuration.
- [x] 1.2 Share Chat Completions transport and decoding across OpenAI, Bedrock and named compatible endpoints while preserving provider identity and native OpenAI behavior.
- [x] 1.3 Expose provider_fn and provider contract types with callback capability checks, request and response validation and execution control checks.

## 2. Compatibility and documentation

- [x] 2.1 Exercise all four built-ins with offline tool round trips, malformed responses, transport errors, registered agents and direct model tasks.
- [x] 2.2 Verify gateway URL prefixes, bearer credentials, model IDs, error attribution and tool correlation using loopback fixtures.
- [x] 2.3 Test callback registration, unsupported input, invalid responses and cancellation before invocation.
- [x] 2.4 Document Bedrock limitations, OpenRouter and Vercel configuration, callback responsibilities and direct trait implementations.

## 3. Final verification

- [x] 3.1 Verify reserved callback IDs, text-only callbacks returning tool calls and deadlines expiring during callback execution with targeted regression tests.
- [x] 3.2 Run formatting, strict workspace Clippy, locked workspace tests and strict OpenSpec validation against the final changes. Record any skipped checks.

## Verification results

All four callback tests passed, including the three regression cases in 3.1.
Workspace formatting and strict Clippy passed. The locked workspace suite
passed 180 tests with zero failures. Two PostgreSQL tests were ignored by
default because they require a disposable AGENT360_TEST_POSTGRES database.
They cover reopening user memory and approvals, and migrating version 1 IDs
and parent relationships. Strict OpenSpec validation passed all 18 items.
Provider protocol verification used offline fixtures.
