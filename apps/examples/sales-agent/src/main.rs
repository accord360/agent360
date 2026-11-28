//! Offline sales app: one root, a default sales agent and an independent executor.
use agent360_core::{ComponentCall, RunStore, StateStore};
use agent360_core::{
    Error, Executor, ModelProvider, ModelRequest, ModelResponse, Result, Role, ToolDefinition,
    TypedTool,
};
use agent360_sdk::{
    Agent, Agent360Harness, AgentPolicy, AgentRegistration, Binding, ChatSurface, CliConfig,
    Contract, Effect, Graph, HarnessConfig, IncomingEvent, Input, Node, RuntimeSettings,
    Transition, Trigger, VerifiedCaller, tasks::CallTask,
};
use agent360_server::{
    http,
    slack::{SlackAdapter, SlackDelivery, SlackMessage},
};
use agent360_storage::MemoryRunStore;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

/// A scripted fixture for this fixed scenario, not a live LLM or a text parser.
struct SalesFixture;
impl ModelProvider for SalesFixture {
    fn complete(&self, request: &ModelRequest) -> Result<ModelResponse> {
        let message = request
            .messages
            .last()
            .ok_or_else(|| Error("missing message".into()))?;
        match message.role {
            Role::User => Ok(ModelResponse::ToolCall {
                name: "qualify_lead".into(),
                arguments: serde_json::json!({
                    "company": "Acme", "seats": 30, "monthly_budget_usd": 1200
                }),
            }),
            Role::Tool => Ok(ModelResponse::Text {
                text: format!("Offline sales qualification: {}", message.content),
            }),
            _ => Err(Error("sales fixture expects user or tool message".into())),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeadInput {
    company: String,
    seats: u32,
    monthly_budget_usd: u32,
}

#[derive(Serialize)]
struct Qualification {
    company: String,
    estimated_monthly_usd: u64,
    qualified: bool,
    next_step: &'static str,
}

fn qualify_lead(lead: LeadInput) -> Result<Qualification> {
    if lead.company.trim().is_empty() || lead.seats == 0 {
        return Err(Error(
            "company and a positive seat count are required".into(),
        ));
    }
    // Example pricing only: USD 25 per seat monthly, with a 10-seat team minimum.
    let estimate = u64::from(lead.seats) * 25;
    let qualified = lead.seats >= 10 && u64::from(lead.monthly_budget_usd) >= estimate;
    Ok(Qualification {
        company: lead.company,
        estimated_monthly_usd: estimate,
        qualified,
        next_step: if qualified {
            "Prepare an internal demo agenda"
        } else {
            "Review team size and budget"
        },
    })
}

/// Independent core executor: creates a local internal note, without a model loop.
struct SalesNote;
impl Executor for SalesNote {
    fn execute(&self, input: &str) -> Result<String> {
        Ok(format!("Internal sales note: {input}"))
    }
}

struct HrFixture;
impl ModelProvider for HrFixture {
    fn complete(&self, request: &ModelRequest) -> Result<ModelResponse> {
        Ok(ModelResponse::Text {
            text: format!(
                "Offline HR: {}",
                request
                    .messages
                    .last()
                    .map(|m| m.content.as_str())
                    .unwrap_or("")
            ),
        })
    }
}
fn agent_workflow(key: &str, agent: &str) -> Graph {
    let step = Node {
        id: "answer".into(),
        version: "1".into(),
        task: Arc::new(CallTask(ComponentCall::Agent { key: agent.into() })),
        input: Input::Root,
        output: Contract::typed::<String>(),
        next: Transition::End,
        effect: Effect::Pure,
        reviewer: None,
    };
    Graph {
        id: key.into(),
        version: "1".into(),
        start: "answer".into(),
        nodes: BTreeMap::from([("answer".into(), step)]),
        input: Contract::typed::<String>(),
        output: Contract::typed::<String>(),
        max_steps: 8,
    }
}
fn application<S: RunStore + StateStore + 'static>(
    store: Arc<S>,
    require_approval: bool,
) -> Result<Agent360Harness<'static, Arc<S>>> {
    let provider = Arc::new(SalesFixture);
    let tool = Arc::new(TypedTool::new(
        ToolDefinition {
            name: "qualify_lead".into(),
            description: "Assess team size and budget using example seat pricing".into(),
            input_schema: serde_json::json!({"type":"object","properties":{"company":{"type":"string"},"seats":{"type":"integer","minimum":1},"monthly_budget_usd":{"type":"integer","minimum":0}},"required":["company","seats","monthly_budget_usd"],"additionalProperties":false}),
        },
        qualify_lead,
    ));
    // One explicit application configuration: no discovery or user workflow code in a database.
    let mut config = HarnessConfig::new(store.clone());
    config.runtime = RuntimeSettings {
        application: constants::APPLICATION_KEY.into(),
        release: if require_approval {
            "sales-demo-approval-v1"
        } else {
            "sales-demo-v1"
        }
        .into(),
        ..RuntimeSettings::default()
    };
    config.agents = vec![
        AgentRegistration::Owned {
            key: "sales".into(),
            agent: Agent::new(
                "sales",
                "Use qualify_lead and report the internal next step.",
                "fixture/sales",
            )
            .with_description("Qualifies leads and recommends a sales follow-up."),
            provider: provider.clone(),
            tools: vec![tool.clone()],
        },
        AgentRegistration::Owned {
            key: "hr".into(),
            agent: Agent::new("hr", "Answer HR questions.", "fixture/hr"),
            provider: Arc::new(HrFixture),
            tools: vec![],
        },
    ];
    let mut sales = agent_workflow("sales-flow", "sales");
    if require_approval {
        sales
            .nodes
            .get_mut("answer")
            .expect("sales answer step")
            .reviewer = Some("demo-owner".into());
    }
    config.workflows = vec![
        ("sales-flow".into(), sales),
        ("hr-flow".into(), agent_workflow("hr-flow", "hr")),
    ];
    config.tools = vec![("qualify_lead".into(), tool)];
    config.providers = vec![("sales-model".into(), provider)];
    config.surfaces = vec![
        ("web".into(), ChatSurface::Web),
        ("slack".into(), ChatSurface::Slack),
    ];
    config
        .triggers
        .push(("sales-webhook".into(), Trigger::Webhook));
    config.bindings.push(Binding {
        trigger: "sales-webhook".into(),
        target: None,
        workflow: "sales-flow".into(),
        translate: Ok,
    });
    for (agent, workflow, surfaces) in [
        (
            "sales",
            "sales-flow",
            BTreeSet::from(["web".into(), "slack".into()]),
        ),
        ("hr", "hr-flow", BTreeSet::from(["web".into()])),
    ] {
        config.bind_agent_messages(
            agent,
            workflow,
            AgentPolicy {
                surfaces,
                short_term_messages: 8,
                ..AgentPolicy::default()
            },
        );
    }
    // These are explicit capabilities. They may use another app-supplied database.
    config.conversation_store = Some(store.clone());
    config.memory_store = Some(store);
    // mcp_servers and optional executors are empty: normal agent/workflow usage needs neither.
    Agent360Harness::from_config(config)
}
#[derive(Default)]
struct OfflineDelivery(Mutex<BTreeSet<String>>);
impl SlackDelivery for OfflineDelivery {
    fn deliver(
        &self,
        channel: &str,
        thread: &str,
        content: &serde_json::Value,
        key: &str,
    ) -> Result<()> {
        if self
            .0
            .lock()
            .map_err(|_| Error("delivery lock".into()))?
            .insert(key.into())
        {
            let _ = (channel, thread, content);
            println!("Mock Slack reply accepted by the local fixture sink");
        }
        Ok(())
    }
}
struct LocalIdentity {
    token: String,
}
impl http::IdentityVerifier for LocalIdentity {
    fn verify(&self, headers: &agent360_server::http::HeaderMap) -> Result<VerifiedCaller> {
        if headers.get("authorization").and_then(|v| v.to_str().ok())
            == Some(format!("Bearer {}", self.token).as_str())
        {
            VerifiedCaller::new("demo-owner")
        } else {
            Err(Error("invalid local example bearer token".into()))
        }
    }
}

struct OfflineSlackVerifier {
    token: String,
}
impl http::SlackVerifier for OfflineSlackVerifier {
    fn verify(&self, headers: &agent360_server::http::HeaderMap, _: &[u8]) -> Result<()> {
        if headers.get("authorization").and_then(|v| v.to_str().ok())
            == Some(format!("Bearer {}", self.token).as_str())
        {
            Ok(())
        } else {
            Err(Error("invalid mock Slack token".into()))
        }
    }
}
mod constants;
fn run<S: RunStore + StateStore + 'static>(
    store: Arc<S>,
    durable: bool,
    arguments: Vec<String>,
) -> Result<()> {
    let require_approval = arguments.first().is_some_and(|arg| arg == "start-api")
        && (arguments
            .iter()
            .any(|arg| arg == "--require-sales-approval")
            || std::env::var("AGENT360_EXAMPLE_REQUIRE_SALES_APPROVAL").as_deref() == Ok("true"));
    let mut app = application(store.clone(), require_approval)?;
    let caller = VerifiedCaller::new("demo-owner")?;
    use agent360_server::slack_connection::{
        SlackConnection, SlackConnectionEnv, SlackConnectionMode, SlackConnections,
    };
    let sales_prefix = SlackConnection::environment_prefix(constants::APPLICATION_KEY, "sales")?;
    let slack = SlackConnectionEnv::new(&sales_prefix);
    match arguments.first().map(String::as_str) {
        Some("link-slack-user") => {
            if !durable {
                return Err(Error(
                    "configure durable SQLite or PostgreSQL before linking a verified Slack user"
                        .into(),
                ));
            }
            let member = arguments
                .get(1)
                .filter(|id| {
                    arguments.len() == 2
                        && id.len() > 1
                        && matches!(id.as_bytes()[0], b'U' | b'W')
                        && id
                            .bytes()
                            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                })
                .ok_or_else(|| {
                    Error("usage: sales-agent link-slack-user <verified Slack member ID>".into())
                })?;
            let delivery = slack.delivery(store, constants::APPLICATION_KEY, "slack")?;
            app.bind_surface_user(&caller, "slack", delivery.workspace(), member)?;
            println!("Linked the verified Slack member to the local demo owner.");
            Ok(())
        }
        Some("start-cli") => app.start_cli(CliConfig::new(arguments[1..].to_vec(), caller)),
        Some("start-api") => {
            let listen = arguments
                .get(1)
                .filter(|value| !value.starts_with("--"))
                .map(String::as_str)
                .unwrap_or(constants::DEFAULT_LISTEN)
                .parse::<std::net::SocketAddr>()
                .map_err(|e| Error(e.to_string()))?;
            let configured = std::env::var("AGENT360_EXAMPLE_TOKEN").ok();
            if !listen.ip().is_loopback() && configured.is_none() {
                return Err(Error(
                    "set AGENT360_EXAMPLE_TOKEN before binding a non-loopback interface".into(),
                ));
            }
            let token = configured.unwrap_or_else(|| constants::DEFAULT_TOKEN.into());
            let manifest_from_env = std::env::var("AGENT360_EXAMPLE_SLACK_MANIFEST_MODE")
                .ok()
                .filter(|value| !value.is_empty());
            if manifest_from_env
                .as_deref()
                .is_some_and(|value| !matches!(value, "http" | "socket"))
            {
                return Err(Error(
                    "AGENT360_EXAMPLE_SLACK_MANIFEST_MODE must be http or socket".into(),
                ));
            }
            let manifest_mode = arguments
                .iter()
                .position(|arg| arg == "--slack-manifest-mode")
                .map(|index| {
                    arguments
                        .get(index + 1)
                        .map(String::as_str)
                        .filter(|mode| matches!(*mode, "http" | "socket"))
                        .ok_or_else(|| Error("--slack-manifest-mode must be http or socket".into()))
                })
                .transpose()?
                .or(manifest_from_env.as_deref());
            let mode = arguments
                .windows(2)
                .find(|args| args[0] == "--slack-mode")
                .map(|args| args[1].as_str())
                .unwrap_or(if manifest_mode.is_some() {
                    "off"
                } else {
                    "fixture"
                });
            let live = matches!(mode, "http" | "socket");
            if manifest_mode.is_some()
                && ((live && manifest_mode != Some(mode)) || mode == "fixture")
            {
                return Err(Error("select off for manifest preview, or make the manifest mode match the live Slack mode".into()));
            }
            let mut api = http::ApiConfig::new(
                listen,
                Arc::new(LocalIdentity {
                    token: token.clone(),
                }),
            );
            if let Some(connection_mode) = manifest_mode.or(live.then_some(mode)) {
                if live && !durable {
                    return Err(Error("live Slack modes require durable SQLite or PostgreSQL for acceptance and reply delivery".into()));
                }
                let transport = if connection_mode == "http" {
                    SlackConnectionMode::HttpEvents
                } else {
                    SlackConnectionMode::SocketMode
                };
                let mut connection = SlackConnection::new("slack", transport);
                connection.preview = !live;
                let mut connections = SlackConnections::default();
                connections.add_agent("sales", connection)?;
                api = api.with_slack_connections(connections, store.clone());
            }
            match mode {
                "fixture" => {
                    app.bind_surface_user(&caller, "slack", "demo-team", "demo-user")?;
                    api.http.slack = Some(http::SlackIngressSettings::fixture(
                        "slack",
                        "sales",
                        Arc::new(OfflineSlackVerifier {
                            token: token.clone(),
                        }),
                        Arc::new(OfflineDelivery::default()),
                    ));
                }
                "http" | "socket" | "off" => {}
                _ => {
                    return Err(Error(
                        "--slack-mode must be fixture, http, socket or off".into(),
                    ));
                }
            }
            println!("Starting Agent360 API on {listen}; Slack transport: {mode}");
            tokio::runtime::Runtime::new()
                .map_err(|e| Error(e.to_string()))?
                .block_on(app.start_api(api))
        }
        Some("help" | "--help" | "-h") => {
            println!(
                "sales-agent [start-api [127.0.0.1:3600] [--slack-mode fixture|http|socket|off] [--slack-manifest-mode http|socket] [--require-sales-approval] | start-cli <command> | link-slack-user <verified Slack member ID>]\nNo mode runs the offline one-shot demo. Set AGENT360_EXAMPLE_DB for SQLite or AGENT360_EXAMPLE_POSTGRES_HOST for PostgreSQL persistence."
            );
            Ok(())
        }
        Some(other) => Err(Error(format!("unknown mode: {other}"))),
        None => {
            app.bind_surface_user(&caller, "slack", "demo-team", "demo-user")?;
            // Optional escape hatch, deliberately separate from ordinary app configuration.
            app.register_executor("sales-note", SalesNote)?;
            println!("Agent360 offline sales application (scripted fixture)");
            for component in app.components() {
                println!("  {} ({:?})", component.key, component.kind);
            }
            let request = "Qualify Acme: 30 seats and USD 1200 monthly budget.";
            println!(
                "Direct sales invocation: {}",
                app.get("sales")?.execute(request)?
            );
            println!(
                "{}",
                app.invoke("sales-note", "Acme needs a team demo agenda.")?
            );
            let tracked = app.dispatch(
                IncomingEvent {
                    trigger: "user-message".into(),
                    event_id: "web-demo".into(),
                    target: Some("sales".into()),
                    surface: Some("web".into()),
                    thread: Some("web-demo".into()),
                    conversation: None,
                    payload: serde_json::json!(request),
                },
                &caller,
                None,
            )?;
            println!(
                "Web workflow {}: {:?}",
                tracked.run.workflow, tracked.run.status
            );
            let slack = SlackAdapter {
                surface: "slack".into(),
                trigger: "user-message".into(),
            }
            .handle(
                &app,
                SlackMessage {
                    event_id: "slack-demo".into(),
                    team: "demo-team".into(),
                    external_user: "demo-user".into(),
                    channel: "demo-channel".into(),
                    thread: "demo-thread".into(),
                    agent: "sales".into(),
                    content: serde_json::json!(request),
                },
                &caller,
                None,
                &OfflineDelivery::default(),
            )?;
            println!(
                "Slack uses the same workflow {}: {:?}",
                slack.run.workflow, slack.run.status
            );
            let hr = app.dispatch(
                IncomingEvent {
                    trigger: "user-message".into(),
                    event_id: "hr-demo".into(),
                    target: Some("hr".into()),
                    surface: Some("web".into()),
                    thread: Some("hr-demo".into()),
                    conversation: None,
                    payload: serde_json::json!("What is the leave policy?"),
                },
                &caller,
                None,
            )?;
            println!(
                "Same trigger, addressed HR workflow {}: {:?}",
                hr.run.workflow, hr.run.status
            );
            Ok(())
        }
    }
}
fn main() -> Result<()> {
    let arguments = std::env::args().skip(1).collect();
    if let Ok(host) = std::env::var("AGENT360_EXAMPLE_POSTGRES_HOST") {
        if std::env::var_os("AGENT360_EXAMPLE_DB").is_some() {
            return Err(Error(
                "choose either PostgreSQL or SQLite example storage".into(),
            ));
        }
        let database = std::env::var("AGENT360_EXAMPLE_POSTGRES_DB")
            .unwrap_or_else(|_| constants::DEFAULT_POSTGRES_DATABASE.into());
        let user = std::env::var("AGENT360_EXAMPLE_POSTGRES_USER")
            .unwrap_or_else(|_| constants::DEFAULT_POSTGRES_DATABASE.into());
        let password = std::env::var("AGENT360_EXAMPLE_POSTGRES_PASSWORD")
            .ok()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                Error(
                    "set AGENT360_EXAMPLE_POSTGRES_PASSWORD for the private development database"
                        .into(),
                )
            })?;
        return run(
            Arc::new(
                agent360_storage::PostgresStore::connect_local_with_credentials(
                    &host, &database, &user, &password,
                )?,
            ),
            true,
            arguments,
        );
    }
    if let Ok(path) = std::env::var("AGENT360_EXAMPLE_DB") {
        let path = std::path::Path::new(&path);
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| Error(e.to_string()))?;
        }
        run(
            Arc::new(agent360_storage::SqliteStore::open(path)?),
            true,
            arguments,
        )
    } else {
        run(Arc::new(MemoryRunStore::default()), false, arguments)
    }
}
