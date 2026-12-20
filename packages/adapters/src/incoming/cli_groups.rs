//! Translate resource-oriented syntax into the existing trusted CLI actions.
use agent360_core::{Error, Result};

const AGENTS: &str = "agents list | prompt KEY TEXT | chat KEY TEXT [--event ID --thread THREAD]";
const WORKFLOWS: &str = "workflows list | run KEY RUN_ID JSON";
const RUNS: &str = "runs inspect ID | cancel ID | children ID [OFFSET] [LIMIT] | retry-child ID CHILD | approve ID STEP allow|deny";

pub(super) struct Command {
    pub args: Vec<String>,
    pub json: bool,
    pub grouped: bool,
}

pub(super) fn parse(mut args: Vec<String>) -> Result<Command> {
    let help = match args.first().map(String::as_str) {
        Some("agents") => AGENTS,
        Some("workflows") => WORKFLOWS,
        Some("runs") => RUNS,
        _ => {
            return Ok(Command {
                args,
                json: false,
                grouped: false,
            });
        }
    };
    let json = args.last().is_some_and(|s| s == "--json");
    if json {
        args.pop();
    }
    let usage = || Error(format!("usage: {help} [--json]"));
    let group = args[0].as_str();
    let op = args.get(1).map(String::as_str).unwrap_or("help");
    let tail = args.get(2..).unwrap_or_default();
    let mut out = vec![];
    match (group, op, tail) {
        (_, "help" | "--help" | "-h", []) => out.extend(["group-help".into(), help.into()]),
        ("agents" | "workflows", "list", []) => out.extend(["list".into(), group.into()]),
        ("agents", "prompt", [key, text]) if !text.trim().is_empty() => {
            out.extend(["agent".into(), key.clone(), text.clone()]);
        }
        ("agents", "chat", [key, text, flags @ ..]) if !text.trim().is_empty() => {
            let (event, thread) = match flags {
                [] => (super::new_id(), super::new_id()),
                [a, id, b, t] if a == "--event" && b == "--thread" => (id.clone(), t.clone()),
                [a, t, b, id] if a == "--thread" && b == "--event" => (id.clone(), t.clone()),
                _ => return Err(usage()),
            };
            out.extend(["message".into(), key.clone(), event, thread, text.clone()]);
        }
        ("workflows", "run", [_, _, _]) => {
            out.push("workflow".into());
            out.extend_from_slice(tail);
        }
        ("runs", "inspect" | "cancel", [_])
        | ("runs", "retry-child", [_, _])
        | ("runs", "children", [_] | [_, _] | [_, _, _])
        | ("runs", "approve", [_, _, _]) => out.extend_from_slice(&args[1..]),
        _ => return Err(usage()),
    }
    if out
        .iter()
        .skip(1)
        .any(|s| s.trim().is_empty() || s == "--json")
    {
        return Err(usage());
    }
    Ok(Command {
        args: out,
        json,
        grouped: true,
    })
}
