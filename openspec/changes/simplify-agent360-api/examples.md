# Proposed SDK examples

These sketches define the intended developer experience. They target the new
API and will become compile-tested examples during implementation.

## Echo Agent — offline first

The existing Echo fixture asks for a tool named echo. Keep the CLI demo's
recorded execution path alongside this short standalone example.

```rust
use agent360_sdk::prelude::*;

#[tool(args)]
fn echo(text: String) -> String {
    text
}

#[tokio::main]
async fn main() -> Result<()> {
    let agent = AgentBuilder::new("echo")
        .model(Model::new(EchoProvider, "fixture/echo"))
        .instructions("Echo the input using the echo tool.")
        .tool(echo::register())
        .build()?;

    println!("{}", agent.prompt("Hello, Agent360").await?);
    Ok(())
}
```

## GTM Agents — model, tool and memory

This opt-in snippet demonstrates configuration. The actual GTM migration
keeps its grounded intake wrapper, fixture selection, qualification tool,
per-agent policies and existing call limits. A live prompt can incur charges.

```rust
use agent360_sdk::prelude::*;

#[tool(args)]
fn quote(seats: u32) -> u64 {
    u64::from(seats) * 25
}

let sales = AgentBuilder::new("sales")
    .model(Gemini::from_env()?.model("gemini-3.1-flash-lite"))
    .instructions("Use quote for monthly seat pricing.")
    .tool(quote::register())
    .short_term_memory(8)
    .max_model_calls(4)
    .build()?;

let mut chat = sales.chat();
chat.prompt("We have 12 seats.").await?;
let answer = chat.prompt("What is the monthly price?").await?;
```

To opt into long-term memory, configure the agent and pass an existing
verified caller and scoped conversation ID through the application.

```rust
let assistant = AgentBuilder::new("support")
    .model(model)
    .instructions("Help with account questions.")
    .short_term_memory(12)
    .long_term_memory(LongTermMemory::new()
        .retention_days(90)
        .max_entries(1000)
        .retrieve_limit(10)
        .write_after_reply(false))
    .build()?;

let app = ApplicationBuilder::new("support-app")
    .agent(assistant)
    .storage(run_store)
    .memory(memory_backend)
    .build()?;

let mut chat = app.chat("support", verified_caller, conversation_id)?;
chat.prompt("Continue my support request.").await?;
```

## Workflow Lab — keep explicit graphs

Use the same application builder for the workflow-only host. Keep the lab's
actual graph, approval and digest definitions in their existing modules.

```rust
let app = ApplicationBuilder::new("workflow-lab")
    .storage(sqlite_store)
    .workflow(pricing_graph)
    .workflow(digest_graph)
    .build()?;
```

## Migration map

| Existing authoring path | New common path |
| --- | --- |
| Agent definition plus provider and tool registration | AgentBuilder with a bound model and explicit tools |
| Explicit synchronous invocation | Await a standalone prompt |
| Full policy struct for recent history | Set short-term memory on the agent |
| Host-built conversation context | Scoped chat using a verified caller |
| Hand-built application configuration | ApplicationBuilder with advanced configuration available |

## HTTP and CLI quickstart for GTM Agents

The short request, grouped commands and response below are proposed contracts.
Use the fixture provider and a local test token. The CLI and API must use the
same store and authorized principal to inspect the same execution.

```sh
export AGENT360_EXAMPLE_MODEL_PROVIDER=fixture
cargo run -p agent360-gtm-agents --locked -- start-api 127.0.0.1:3600
```

From another terminal, start a new thread with the configured local bearer token.

```sh
base=http://127.0.0.1:3600/v1
curl -sS "$base/agents/gtm/chat" \
  -H "Authorization: Bearer $AGENT360_EXAMPLE_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"content":"Qualify Acme: 12 seats and USD 600 monthly budget."}'
```

Illustrative short-form success response with placeholder IDs.

```json
{
  "event_id": "evt-1",
  "thread": "thread-1",
  "run_id": "run-1",
  "status": "succeeded",
  "content": "Offline GTM qualification: ..."
}
```

For a new turn that can be retried, reuse the returned thread and choose a
fresh event ID before the first send. Retry with the same ID and payload.
Use the actual IDs returned by the running app.

```sh
curl -sS "$base/agents/gtm/chat" \
  -H "Authorization: Bearer $AGENT360_EXAMPLE_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"event_id":"evt-2","thread":"thread-1","content":"Qualify Acme"}'

curl -sS "$base/runs/run-1" -H "Authorization: Bearer $AGENT360_EXAMPLE_TOKEN"
```

Equivalent CLI flow for an independent conversation, using a persistent fixture
database and the run ID returned by the CLI.

```sh
export AGENT360_EXAMPLE_MODEL_PROVIDER=fixture
export AGENT360_EXAMPLE_DB=./gtm-example.sqlite
gtm-agents start-cli agents list
gtm-agents start-cli agents chat gtm "Qualify Acme" --json
gtm-agents start-cli runs inspect "$RUN_ID" --json
```

## Operation mapping

CLI examples below omit the host's start-cli prefix. Legacy forms remain valid.
A dash denotes an interface where this change introduces no equivalent.

| Operation | Preferred CLI | Legacy CLI | HTTP under /v1 |
| --- | --- | --- | --- |
| Direct prompt | agents prompt KEY TEXT | agent KEY TEXT | — |
| Scoped chat | agents chat KEY TEXT --event ID --thread THREAD | message KEY ID THREAD TEXT | POST /agents/{agent}/chat |
| Start workflow | workflows run KEY ID JSON | workflow KEY ID JSON | — |
| Inspect | runs inspect ID | inspect ID | GET /runs/{run} |
| Cancel | runs cancel ID | cancel ID | POST /runs/{run}/cancel |
| Review | runs approve ID STEP allow | approve ID STEP allow | — |
| Children | runs children ID | children ID | GET /runs/{run}/children |
| Retry child | runs retry-child ID CHILD | retry-child ID CHILD | POST /runs/{run}/children/{child}/retry |

## Workflow Lab and Echo terminal compatibility

Keep the current example binaries and preserve their specialized commands.
Exercise the following after migrating the host and workflow declarations.

```sh
cargo run -p agent360-echo-agent --bin agent360 --locked -- demo "Hello, Agent360"
db="$(mktemp -d)/quote.sqlite"
cargo run -p agent360-workflow-lab --locked -- run "$db"
cargo run -p agent360-workflow-lab --locked -- inspect "$db"
cargo run -p agent360-workflow-lab --locked -- approve "$db"
cargo run -p agent360-workflow-lab --locked -- resume "$db"
```

Expect the lab to pause for review and resume from the stored branch outputs.
Show CLI JSON inspection and human-readable summaries in the migrated guides.
