//! SDK entry points; concrete transports own parsing, listeners and authentication.
use crate::{Agent360Harness, ComponentKind, IncomingEvent, VerifiedCaller};
use agent360_core::{Error, Invocation, Result, RunStore};
use serde_json::json;

pub trait ApiAdapter<A>: Send {
    fn start(self, application: A) -> impl std::future::Future<Output = Result<()>> + Send;
}
pub struct CliConfig {
    pub arguments: Vec<String>,
    pub caller: VerifiedCaller,
    pub message_trigger: String,
    pub surface: String,
}
impl CliConfig {
    pub fn new(arguments: Vec<String>, caller: VerifiedCaller) -> Self {
        Self {
            arguments,
            caller,
            message_trigger: crate::constants::DEFAULT_USER_MESSAGE_TRIGGER.into(),
            surface: "web".into(),
        }
    }
}
impl<S: RunStore> Agent360Harness<'_, S> {
    pub async fn start_api<A: ApiAdapter<Self>>(self, adapter: A) -> Result<()> {
        adapter.start(self).await
    }
    /// Local CLI adapter. The executable supplies a verified local caller.
    pub fn start_cli(&self, config: CliConfig) -> Result<()> {
        self.validate()?;
        let arguments = &config.arguments;
        let command = arguments.first().map(String::as_str).unwrap_or("help");
        match command {
            "help" | "--help" | "-h" => println!(
                "Agent360 application CLI\n  list [agents|workflows|tools|mcp-servers|surfaces|triggers]\n  agent <key> <text>\n  workflow <key> <run-id> <json>\n  message <agent> <event-id> <thread> <text>\n  inspect <run-id>\n  approve <run-id> <step> <allow|deny>"
            ),
            "list" => match arguments.get(1).map(String::as_str) {
                None => {
                    for c in self.components() {
                        println!("{}\t{:?}", c.key, c.kind);
                    }
                }
                Some("agents" | "workflows") => {
                    let kind = if arguments[1] == "agents" {
                        ComponentKind::Agent
                    } else {
                        ComponentKind::Workflow
                    };
                    for c in self.components().into_iter().filter(|c| c.kind == kind) {
                        println!("{}", c.key);
                    }
                }
                Some("tools") => {
                    for key in self.tools.keys() {
                        println!("{key}");
                    }
                }
                Some("mcp-servers") => {
                    for key in self.mcp_servers() {
                        println!("{key}");
                    }
                }
                Some("surfaces") => {
                    for key in self.surfaces.keys() {
                        println!("{key}");
                    }
                }
                Some("triggers") => {
                    for key in self.triggers.keys() {
                        println!("{key}");
                    }
                }
                _ => return Err(Error("unknown list category".into())),
            },
            "agent" => {
                if arguments.len() < 3 {
                    return Err(Error("agent requires key and input".into()));
                }
                println!("{}", self.invoke(&arguments[1], &arguments[2..].join(" "))?);
            }
            "workflow" => {
                if arguments.len() != 4 {
                    return Err(Error("workflow requires key, run ID and JSON input".into()));
                }
                let input =
                    serde_json::from_str(&arguments[3]).map_err(|e| Error(e.to_string()))?;
                let user = self.ensure_user(&config.caller)?;
                let context = Invocation {
                    caller: config.caller.id().into(),
                    user_id: Some(user.id),
                    ..Invocation::default()
                };
                println!(
                    "{}",
                    serde_json::to_string_pretty(&self.run_workflow(
                        &arguments[1],
                        &arguments[2],
                        input,
                        context
                    )?)
                    .map_err(|e| Error(e.to_string()))?
                );
            }
            "message" => {
                if arguments.len() < 5 {
                    return Err(Error(
                        "message requires agent, event ID, thread and text".into(),
                    ));
                }
                let event = IncomingEvent {
                    trigger: config.message_trigger,
                    event_id: arguments[2].clone(),
                    target: Some(arguments[1].clone()),
                    surface: Some(config.surface),
                    thread: Some(arguments[3].clone()),
                    conversation: None,
                    payload: json!(arguments[4..].join(" ")),
                };
                println!(
                    "{}",
                    serde_json::to_string_pretty(&self.dispatch(event, &config.caller, None)?)
                        .map_err(|e| Error(e.to_string()))?
                );
            }
            "inspect" => {
                if arguments.len() != 2 {
                    return Err(Error("inspect requires a workflow run ID".into()));
                }
                let run = self.graph_run(&arguments[1])?;
                if run.context.caller != config.caller.id() {
                    return Err(Error("run not found in caller scope".into()));
                }
                println!(
                    "{}",
                    serde_json::to_string_pretty(&run).map_err(|e| Error(e.to_string()))?
                );
            }
            "approve" => {
                if arguments.len() != 4 {
                    return Err(Error("approve requires run, step and allow/deny".into()));
                }
                let allow = match arguments[3].as_str() {
                    "allow" => true,
                    "deny" => false,
                    _ => return Err(Error("decision must be allow or deny".into())),
                };
                self.decide(&arguments[1], &arguments[2], &config.caller, allow)?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&self.resume_workflow(&arguments[1])?)
                        .map_err(|e| Error(e.to_string()))?
                );
            }
            _ => return Err(Error("unknown command; use help".into())),
        }
        Ok(())
    }
}
