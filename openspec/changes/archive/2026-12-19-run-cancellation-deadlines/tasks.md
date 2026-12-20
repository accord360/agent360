## 1. Harness and providers
- [x] 1.1 Add shared execution controls/deadlines and stop reasons, durable graph/application cancellation, propagation and terminal recovery semantics with focused tests.
- [x] 1.2 Make built-in provider HTTP waits interruptible, preserve common contracts/custom-provider fallback, and add bounded offline cancellation/deadline tests.
## 2. Surfaces
- [x] 2.1 Add authorized API/CLI cancellation, early SSE run metadata and active-state cleanup; test ownership and terminal behavior.
- [x] 2.2 Implement verified/deduplicated Slack Stop routing, native lifecycle cleanup and manifest subscription with offline fixtures.
## 3. Acceptance
- [x] 3.1 Document limits/configuration and run required Rust/OpenSpec/Echo checks.
- [x] 3.2 Rebuild only the API, verify preserved setup and apply endpoint-generated manifest in Slack without synthetic messages or paid calls.
