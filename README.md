# Agent360

## Run your first agent

```sh
cargo run --locked -p agent360-sdk --example quickstart
```

The [offline example](packages/sdk/examples/quickstart.rs) builds an agent,
attaches a typed tool and awaits one reply. See [the API guide](docs/API.md)
for model selection, persistent chats, HTTP and terminal commands.

## Project status

A Rust-first agent platform with an owned agent execution, portable runtime direction,
and a React web Studio direction. This repository is the initial compiling
scaffold; the complete platform and Phase 1 journey are not implemented yet.

## Layout

- `apps/`: Studio foundation and [runnable examples](apps/examples/README.md).
- `packages/`: core, application, SDK, macros, adapters, runtime, storage and providers.
- `docs/`: [product design](docs/PRODUCT.md), [development guide](docs/DEVELOPMENT.md), and [OpenSpec workflow](docs/OPENSPEC.md).

## Try it

With a stable Rust toolchain supporting edition 2024, run from the repository root:

```sh
cargo run -p agent360-echo-agent --bin agent360 -- demo "Hello, Agent360"
cargo run -p agent360-gtm-agents --bin gtm-agents --locked
./.githooks/pre-commit
```

The demo uses a deterministic provider, typed echo tool and in-memory run storage.
Typed graphs, SQLite/PostgreSQL recovery, approvals and local API/CLI startup are
implemented as an initial foundation. [OpenAI, Anthropic, Gemini and Bedrock adapters](docs/PROVIDERS.md)
implement the shared model interface with offline protocol coverage.
[Add a custom provider](docs/PROVIDERS.md#add-a-custom-provider) with an endpoint or a Rust callback. Model-token
streaming and Studio wiring remain deferred.
Register named default agents and custom executors in the SDK
[application root](docs/APPLICATION.md), author components with
[function attributes](docs/AUTHORING.md), or build independently against
[core and runtime](docs/CORE.md).
The fixture demos need no credentials or Agent360 account. There are no Rig or
LangChain dependencies.

For the current Rust API and its persistent local PostgreSQL database:

```sh
test -f .env || cp .env.example .env
# Set GEMINI_API_KEY in .env for the default low-cost Gemini API.
docker compose up --build -d --wait
```

The Compose API selects `gemini-3.1-flash-lite` for GTM and HR. Set
`AGENT360_EXAMPLE_MODEL_PROVIDER=fixture` for a credential-free offline API.
Direct Cargo demos and Echo remain offline by default.
The API binds to loopback on port 3600 by default. Configure another port if an
earlier stack is using it. See the [Compose setup](apps/examples/gtm-agents/README.md#compose)
for the one-shot demo, manifest preview and optional signed Slack tunnel.

## Activate commit checks

Activate the hooks for each clone from the repository root:

```sh
git config --local core.hooksPath .githooks
```

Hook activation is local to each checkout. See the
[development guide](docs/DEVELOPMENT.md) for prerequisites, workspace boundaries,
checks and remaining scope.
