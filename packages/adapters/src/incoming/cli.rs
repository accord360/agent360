//! Local terminal hosting and commands for an application.
use agent360_application::{Application, CliAdapter, ComponentKind, IncomingEvent, VerifiedCaller};
use agent360_core::{
    AgentPhase, AgentProgress, Error, Executor, Invocation, ProgressSink, Result, RunStatus,
    RunStore,
};
use serde_json::json;
use std::{
    io::{IsTerminal, Write},
    sync::{Arc, Mutex},
};

#[derive(Default)]
struct TerminalProgress(Mutex<String>);
impl ProgressSink for TerminalProgress {
    fn emit(&self, progress: AgentProgress) {
        if matches!(
            progress.phase,
            AgentPhase::Completed
                | AgentPhase::Failed
                | AgentPhase::Cancelled
                | AgentPhase::DeadlineExceeded
        ) {
            return; // The command's result is authoritative, including post-model errors.
        }
        let text: String = progress
            .message()
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        if let Ok(mut previous) = self.0.lock() {
            if *previous == text {
                return;
            }
            let mut stderr = std::io::stderr().lock();
            if stderr.is_terminal() {
                let _ = write!(stderr, "\r\x1b[2K{text}");
                let _ = stderr.flush();
            } else {
                let _ = writeln!(stderr, "{text}");
            }
            *previous = text;
        }
    }
}
fn with_progress<T>(
    execute: impl FnOnce(Arc<dyn ProgressSink>) -> Result<T>,
    status: impl FnOnce(&T) -> RunStatus,
) -> Result<T> {
    let result = execute(Arc::new(TerminalProgress::default()));
    let status = result.as_ref().map_or(RunStatus::Failed, status);
    let mut stderr = std::io::stderr().lock();
    if stderr.is_terminal() {
        let _ = write!(stderr, "\r\x1b[2K");
    }
    let _ = writeln!(
        stderr,
        "{}",
        match status {
            RunStatus::Succeeded => "Completed.",
            RunStatus::WaitingForApproval => "Waiting for approval.",
            RunStatus::Failed | RunStatus::Cancelled => "Request failed.",
            _ => "Execution paused.",
        }
    );
    result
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
            message_trigger: crate::constants::DEFAULT_MESSAGE_TRIGGER.into(),
            surface: "web".into(),
        }
    }
}
/// Render a trusted local operator's authorized view with the same contract as HTTP.
pub fn definitions_json<S: RunStore>(
    app: &Application<'_, S>,
    scope: agent360_application::DiscoveryScope<'_>,
    raw: &str,
) -> Result<serde_json::Value> {
    let request = serde_json::from_str(raw)
        .map_err(|_| Error("expected a definitions query object".into()))?;
    app.browse_registry(scope, false, &request)
}
impl<S: RunStore> CliAdapter<Application<'_, S>> for CliConfig {
    fn start(self, app: &Application<'_, S>) -> Result<()> {
        agent360_core::telemetry::observe(agent360_core::telemetry::CLI, || {
            app.validate()?;
            let config = self;
            let parsed = super::cli_groups::parse(config.arguments)?;
            let arguments = &parsed.args;
            let command = arguments.first().map(String::as_str).unwrap_or("help");
            match command {
                "definitions" => {
                    println!(
                        "{}",
                        definitions_json(
                            app,
                            agent360_application::DiscoveryScope::All,
                            arguments.get(1).map_or("{}", String::as_str)
                        )?
                    );
                }
                "group-help" if parsed.grouped => {
                    if parsed.json {
                        println!("{}", json!({"usage":arguments[1]}));
                    } else {
                        println!("{} [--json]", arguments[1]);
                    }
                }
                "list" if parsed.json => {
                    let kind = if arguments[1] == "agents" {
                        ComponentKind::Agent
                    } else {
                        ComponentKind::Workflow
                    };
                    let keys: Vec<_> = app
                        .components()
                        .into_iter()
                        .filter(|c| c.kind == kind)
                        .map(|c| c.key)
                        .collect();
                    println!("{}", json!({(arguments[1].as_str()):keys}));
                }
                "help" | "--help" | "-h" => println!(
                    "Agent360 application CLI\n  definitions [JSON_QUERY]\n  agents | workflows | runs  (use GROUP --help, append --json for scripts)\nLegacy commands:\n  list [agents|workflows|tools|mcp-servers|surfaces|triggers]\n  agent <key> <text>\n  workflow <key> <run-id> <json>\n  message <agent> <event-id> <thread> <text>\n  children <parent-run-id> [offset] [limit]\n  retry-child <parent-run-id> <child-run-id>\n  cancel <run-id>\n  inspect <run-id>\n  approve <run-id> <step> <allow|deny>"
                ),
                "list" => match arguments.get(1).map(String::as_str) {
                    None => {
                        for c in app.components() {
                            println!("{}\t{:?}", c.key, c.kind);
                        }
                    }
                    Some("agents" | "workflows") => {
                        let kind = if arguments[1] == "agents" {
                            ComponentKind::Agent
                        } else {
                            ComponentKind::Workflow
                        };
                        for c in app.components().into_iter().filter(|c| c.kind == kind) {
                            println!("{}", c.key);
                        }
                    }
                    Some("tools") => {
                        for key in app.tool_keys() {
                            println!("{key}");
                        }
                    }
                    Some("mcp-servers") => {
                        for key in app.mcp_servers() {
                            println!("{key}");
                        }
                    }
                    Some("surfaces") => {
                        for key in app.surface_keys() {
                            println!("{key}");
                        }
                    }
                    Some("triggers") => {
                        for key in app.trigger_keys() {
                            println!("{key}");
                        }
                    }
                    _ => return Err(Error("unknown list category".into())),
                },
                "agent" => {
                    if arguments.len() < 3 {
                        return Err(Error("agent requires key and input".into()));
                    }
                    let output = with_progress(
                        |progress| {
                            app.get(&arguments[1])?.execute_with_context(
                                &arguments[2..].join(" "),
                                &Invocation {
                                    progress: Some(progress),
                                    ..Invocation::default()
                                },
                            )
                        },
                        |_| RunStatus::Succeeded,
                    )?;
                    if parsed.json {
                        println!("{}", json!({"content":output}));
                    } else {
                        println!("{output}");
                    }
                }
                "workflow" => {
                    if arguments.len() != 4 {
                        return Err(Error("workflow requires key, run ID and JSON input".into()));
                    }
                    let input =
                        serde_json::from_str(&arguments[3]).map_err(|e| Error(e.to_string()))?;
                    let user = app.ensure_user(&config.caller)?;
                    let context = Invocation {
                        caller: config.caller.id().into(),
                        user_id: Some(user.user_id),
                        ..Invocation::default()
                    };
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&with_progress(
                            |progress| app.run_workflow(
                                &arguments[1],
                                &arguments[2],
                                input,
                                Invocation {
                                    progress: Some(progress),
                                    ..context
                                }
                            ),
                            |run| run.status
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
                    let result = with_progress(
                        |progress| {
                            app.dispatch_with_progress(event, &config.caller, None, progress)
                        },
                        |result| result.run.status,
                    )?;
                    if parsed.grouped {
                        let summary = super::chat_summary(&arguments[2], &arguments[3], &result);
                        if parsed.json {
                            println!("{summary}");
                        } else {
                            println!(
                                "Run {} ({:?})\nThread {}\n{}",
                                result.run.id,
                                result.run.status,
                                arguments[3],
                                summary["content"]["text"]
                                    .as_str()
                                    .or_else(|| summary["content"].as_str())
                                    .unwrap_or_default()
                            );
                        }
                    } else {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&result)
                                .map_err(|e| Error(e.to_string()))?
                        );
                    }
                }
                "children" => {
                    if !(2..=4).contains(&arguments.len()) {
                        return Err(Error(
                            "children requires parent and optional offset/limit".into(),
                        ));
                    }
                    let number = |at: usize, default: usize| -> Result<usize> {
                        arguments
                            .get(at)
                            .map(|s| {
                                s.parse()
                                    .map_err(|_| Error("invalid pagination number".into()))
                            })
                            .unwrap_or(Ok(default))
                    };
                    let report = app.child_runs(
                        &arguments[1],
                        &config.caller,
                        number(2, 0)?,
                        number(3, 128)?,
                    )?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&report).map_err(|e| Error(e.to_string()))?
                    );
                }
                "retry-child" => {
                    if arguments.len() != 3 {
                        return Err(Error("retry-child requires parent and child IDs".into()));
                    }
                    let run = app.retry_child(&arguments[1], &arguments[2], &config.caller)?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&run).map_err(|e| Error(e.to_string()))?
                    );
                }
                "cancel" => {
                    if arguments.len() != 2 {
                        return Err(Error("cancel requires a root run ID".into()));
                    }
                    let run = app
                        .cancel_run(&arguments[1], &config.caller)
                        .map_err(|error| {
                            if parsed.json {
                                println!(
                                    "{}",
                                    json!({"error":agent360_application::operator::Failure::Denied})
                                );
                                Error("run unavailable".into())
                            } else {
                                error
                            }
                        })?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&run).map_err(|e| Error(e.to_string()))?
                    );
                }
                "inspect" => {
                    if arguments.len() != 2 {
                        return Err(Error("inspect requires a workflow run ID".into()));
                    }
                    let run = app
                        .inspect_document(&arguments[1], &config.caller)
                        .map_err(|error| {
                            if parsed.json {
                                println!(
                                    "{}",
                                    json!({"error":agent360_application::operator::Failure::Denied})
                                );
                                Error("run unavailable".into())
                            } else {
                                error
                            }
                        })?;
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
                    app.decide(&arguments[1], &arguments[2], &config.caller, allow)?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&app.resume_decision(
                            &arguments[1],
                            &arguments[2],
                            &config.caller
                        )?)
                        .map_err(|e| Error(e.to_string()))?
                    );
                }
                _ => return Err(Error("unknown command; use help".into())),
            }
            Ok(())
        })
    }
}
