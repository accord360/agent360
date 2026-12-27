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
and a [React web Studio](docs/STUDIO.md). This repository is the initial compiling
scaffold; the complete platform and Phase 1 journey are not implemented yet.

## Layout

- `apps/`: [Studio](apps/studio-web) and [runnable examples](apps/examples/README.md).
- `packages/`: core, application, SDK, macros, adapters, runtime, storage and providers.
- `docs/`: [product design](docs/PRODUCT.md), [development guide](docs/DEVELOPMENT.md), and [OpenSpec workflow](docs/OPENSPEC.md).

## Try it

With a stable Rust toolchain supporting edition 2024, run from the repository root:

```sh
: "${GEMINI_API_KEY:?Export GEMINI_API_KEY to run the live demo}"
cargo run -p agent360-gtm-agents --bin gtm-agents --locked
./.githooks/pre-commit
```

Typed graphs, SQLite/PostgreSQL recovery, approvals and local API/CLI startup are
implemented as an initial foundation. [OpenAI, Anthropic, Gemini and Bedrock adapters](docs/PROVIDERS.md)
implement the shared model interface with offline protocol coverage.
[Add a custom provider](docs/PROVIDERS.md#add-a-custom-provider) with an endpoint or a Rust callback. Model-token
streaming remains deferred.
Register named default agents and custom executors in the SDK
[application root](docs/APPLICATION.md), author components with
[function attributes](docs/AUTHORING.md), or build independently against
[core and runtime](docs/CORE.md).
The SDK quickstart and tests need no credentials. GTM runs require an exported `GEMINI_API_KEY`. There are no Rig or
LangChain dependencies.

## GTM Compose profiles

Choose a profile explicitly. Both start `example-gtm-agents-postgres`,
`example-gtm-agents-harness`, `example-gtm-agents-studio-web`, `slack-tunnel-check`
and `ngrok`, plus a one-shot credential initializer and private VictoriaLogs,
VictoriaTraces and VictoriaMetrics services. See the [diagnostics guide](docs/OBSERVABILITY.md).
Configure [signed Slack HTTP](apps/examples/gtm-agents/README.md#compose)
with the GTM bot token, signing secret, public HTTPS origin and `NGROK_AUTHTOKEN`
in the private root `.env`. Disable Socket Mode in Slack.
Building Studio requires GitHub Packages read access for `@accord360/ui`.
Compose mounts `~/.npmrc` as a build secret. Set `STUDIO_NPMRC` to use
a dedicated auth file instead. Keep credentials outside the repository.

```sh
test -f .env || cp .env.example .env
# Set GEMINI_API_KEY in .env for the default low-cost Gemini API.
docker compose --profile gtm-agents up --build -d --wait
```

Open [Studio](http://127.0.0.1:3000) or check [API health](http://127.0.0.1:8000/health).
Choose **GTM Agents** and [sign in with a configured or generated Studio token](docs/STUDIO.md#gtm-compose-sign-in).

The full profile currently starts the same services.

```sh
docker compose --profile full up --build -d --wait
```

The live Gemini one-shot demo remains opt-in under `demo`. Plain `up` selects
no services unless you set `COMPOSE_PROFILES`.
For an existing project with network overrides, keep the same `-f` files.

Cargo and Compose use `gemini-3.5-flash-lite` for GTM and HR. Model calls may incur charges. Both API profiles also require Slack and ngrok credentials. Run `cargo test --locked -p agent360-gtm-agents` for offline coverage.
The API binds to loopback on port 8000 by default. Configure another port if an
earlier stack is using it. See the [Compose setup](apps/examples/gtm-agents/README.md#compose)
for the one-shot demo, manifest preview and signed Slack tunnel.

## Activate commit checks

Activate the hooks for each clone from the repository root:

```sh
git config --local core.hooksPath .githooks
```

Hook activation is local to each checkout. See the
[development guide](docs/DEVELOPMENT.md) for prerequisites, workspace boundaries,
checks and remaining scope.
