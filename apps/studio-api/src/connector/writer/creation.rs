//! Generate from typed fields on the trusted side. Browser-provided Rust is never
//! used for a creation. The SDK checks module names and project registrations.
use super::*;
use std::collections::BTreeSet;
const ROOT: &str = "src/agent360_src";
pub(super) const ENTRY: &str = "src/agent360_src/project.rs";
fn symbol(id: &str) -> Result<String> {
    let name = id.replace('-', "_");
    require(name.len()<=63&&name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)&&name.split('_').all(|s|!s.is_empty()&&s.bytes().all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()))&&!"as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type unsafe use where while abstract become box do final gen macro override priv try typeof unsized virtual yield project inventory builtins".split_whitespace().any(|s|s==name))?;
    Ok(name)
}
struct Plan<'a> {
    inventory: &'a Value,
    seen: BTreeSet<String>,
    files: BTreeMap<String, String>,
    imports: Vec<String>,
    lines: Vec<String>,
}
impl Plan<'_> {
    fn lookup(&self, kind: &str, id: &str) -> Result<&Value> {
        symbol(id)?;
        let d = self.inventory.get(format!("{kind}/{id}")).ok_or(INVALID)?;
        require(match kind {
            "surface" => d["registered"] == true,
            "step-definition" => d["schema"]["x-agent360-pure-text-step"] == true,
            "model-choice" => d["schema"]["x-agent360-alternate-only"] != true,
            _ => true,
        })?;
        Ok(d)
    }
    fn register(&mut self, kind: &str, id: &str) -> Result<(String, String)> {
        let name = symbol(id)?;
        require(
            self.seen.insert(name.clone()) && self.inventory.get(format!("{kind}/{id}")).is_none(),
        )?;
        self.imports
            .push(format!("use super::{kind}s::{name}::{name};"));
        self.lines.push(format!("{kind}({name});"));
        let file = format!("{ROOT}/{kind}s/{name}.rs");
        Ok((name, file))
    }
    fn agent(&mut self, a: &Value, message: Option<&Value>) -> Result<()> {
        let id = field(a, "id")?;
        let model = field(a, "model")?;
        self.lookup("model-choice", model)?;
        let title = field(a, "name")?.trim();
        let prompt = field(a, "instructions")?;
        require(
            !title.is_empty()
                && title.chars().count() <= 80
                && !title.chars().any(char::is_control)
                && !prompt.trim().is_empty()
                && prompt.len() <= 16000,
        )?;
        let (name, file) = self.register("agent", id)?;
        let mut chain = format!(".model_profile(\"{model}\")");
        let mut tools = vec![];
        for t in a["tools"].as_array().ok_or(INVALID)? {
            let t = t.as_str().ok_or(INVALID)?;
            let n = symbol(t)?;
            require(self.lookup("tool", t)?["files"][0]["path"] == format!("{ROOT}/tools/{n}.rs"))?;
            let entry = format!("super::super::tools::{n}::{n}::attachment()");
            require(!tools.contains(&entry) && tools.len() < 32)?;
            tools.push(entry);
        }
        if !tools.is_empty() {
            chain += &format!(
                "\n        .tools([\n            {},\n        ])",
                tools.join(",\n            ")
            )
        }
        if let Some(m) = message {
            let channels = m["channel"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_else(|| std::slice::from_ref(&m["channel"]));
            let mut ids = Vec::new();
            for id in channels {
                let id = id.as_str().ok_or(INVALID)?;
                self.lookup("surface", id)?;
                require(!ids.contains(&id))?;
                ids.push(id);
            }
            let workflow = field(m, "workflow")?;
            symbol(workflow)?;
            require(!ids.is_empty())?;
            chain += &format!("\n        .channels({ids:?})\n        .on_message(\"{workflow}\")")
        }
        self.files.insert(file,format!("use agent360_sdk::{{LlmAgent, project_source}};\n\n#[agent360_sdk::agent(name = \"{id}\")]\npub(crate) fn {name}() -> LlmAgent {{\n    LlmAgent::new({title:?})\n        .instructions(project_source!(\"agents/prompts/{name}.md\"))\n        {chain}\n}}\n"));
        self.files.insert(
            format!("{ROOT}/agents/prompts/{name}.md"),
            format!("{}\n", prompt.trim_end()),
        );
        Ok(())
    }
    fn workflow(&mut self, v: &Value, workflow: &str, message: bool) -> Result<String> {
        let steps = match field(v, "destination")? {
            "existing" if !message => {
                let file = self.lookup("workflow", workflow)?["files"][0]["path"]
                    .as_str()
                    .ok_or(INVALID)?;
                return symbol(
                    file.strip_prefix("src/agent360_src/workflows/")
                        .and_then(|f| f.strip_suffix(".rs"))
                        .ok_or(INVALID)?,
                );
            }
            "inline" => vec![json!({"kind":"new-agent"})],
            "call" => vec![json!({"kind":"agent","id":v["agentId"]})],
            "steps" => v["steps"].as_array().ok_or(INVALID)?.clone(),
            _ => return Err(INVALID),
        };
        let fresh = steps.iter().filter(|s| s["kind"] == "new-agent").count();
        require((1..=16).contains(&steps.len()) && fresh <= 1 && (!message || fresh == 1))?;
        if fresh == 1 {
            self.agent(&v["agent"], message.then_some(v))?;
        }
        let (name, path) = self.register("workflow", workflow)?;
        let mut items = vec![];
        if !message && steps[0]["kind"] != "field" {
            items.push("agent360_sdk::map(\"event-text\", |event: serde_json::Value| {\n                Ok(event.to_string())\n            })".to_owned());
        }
        let mut calls = 0;
        for (i, step) in steps.iter().enumerate() {
            let n = i + 1;
            let code = match field(step, "kind")? {
                "agent" | "new-agent" => {
                    let id = if step["kind"] == "agent" {
                        let id = field(step, "id")?;
                        self.lookup("agent", id)?;
                        id
                    } else {
                        field(&v["agent"], "id")?
                    };
                    calls += 1;
                    if calls == 1 {
                        format!("ctx.call_agent::<String, String>(\"{id}\")?")
                    } else {
                        format!(
                            "ctx.call_agent_at::<String, String>(\"call-agent-{n}\", \"{id}\")?"
                        )
                    }
                }
                "project" => {
                    let id = field(step, "id")?;
                    self.lookup("step-definition", id)?;
                    format!(
                        "agent360_sdk::Callable::<String, String>::step(\"{id}\")\n                .as_step(\"project-step-{n}\", agent360_sdk::Effect::Pure)"
                    )
                }
                "field" if !message && i == 0 => {
                    let p = field(step, "pointer")?;
                    require(
                        p.starts_with('/')
                            && (2..=256).contains(&p.len())
                            && !p.chars().any(char::is_control)
                            && p.split('~').skip(1).all(|s| s.starts_with(['0', '1'])),
                    )?;
                    format!(
                        "agent360_sdk::map(\"event-field\", |event: serde_json::Value| {{\n                let value = event.pointer({p:?})\n                    .ok_or_else(|| agent360_sdk::Error(\"Event field is missing\".into()))?;\n                Ok(value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string()))\n            }})"
                    )
                }
                "format" => {
                    let t = field(step, "template")?;
                    require(t.len() <= 4096 && t.matches("{{input}}").count() == 1)?;
                    format!(
                        "agent360_sdk::map(\"format-{n}\", |input: String| {{\n                Ok({t:?}.replace(\"{{{{input}}}}\", &input))\n            }})"
                    )
                }
                "approval" => {
                    let r = field(step, "reviewer")?;
                    require(
                        r.len() <= 128
                            && r.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
                            && r.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"._@-".contains(&b)),
                    )?;
                    format!(
                        "agent360_sdk::map(\"approval-{n}\", |input: String| Ok(input))\n                .review_if(true, \"{r}\")"
                    )
                }
                _ => return Err(INVALID),
            };
            items.push(code);
        }
        if message {
            items.push("ctx.reply()?.text(\"reply\")".into());
        }
        let context = if calls > 0 { "ctx" } else { "_ctx" };
        let types = if message {
            "String, agent360_sdk::messaging::Reply"
        } else {
            "serde_json::Value, String"
        };
        let max = 8.max(items.len() + 2);
        let chain = items
            .iter()
            .map(|item| format!("            .then({item})\n"))
            .collect::<String>();
        self.files.insert(path,format!("use agent360_sdk::{{Workflow, WorkflowBuilder}};\n\n#[agent360_sdk::workflow(name = \"{workflow}\")]\npub(crate) fn {name}() -> Workflow<{types}> {{\n    Workflow::deferred(|{context}| {{\n        WorkflowBuilder::new(\"{workflow}\")\n            .version(\"1\")\n            .start(agent360_sdk::builtins::START)\n{chain}            .max_steps({max})\n            .end(agent360_sdk::builtins::END)\n    }})\n}}\n"));
        for (key, include) in [
            ("END", true),
            ("START", true),
            ("CALL_AGENT", calls > 0),
            ("REPLY", message),
        ] {
            if include {
                self.lines
                    .insert(0, format!("step(agent360_sdk::builtins::{key});"))
            }
        }
        Ok(name)
    }
    fn route(&mut self, v: &Value) -> Result<()> {
        let trigger = field(v, "trigger")?;
        let target = self.workflow(v, field(v, "workflow")?, trigger == "message")?;
        let definition = match trigger {
            "message" => return Ok(()),
            "webhook" => {
                "builtins::WEBHOOK.verify(agent360_sdk::WebhookAccess::VerifiedCaller)".to_owned()
            }
            "schedule" => {
                let (h, m) = field(v, "time")?.split_once(':').ok_or(INVALID)?;
                require(
                    h.len() == 2
                        && m.len() == 2
                        && h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit()),
                )?;
                let h = h.parse::<u8>().map_err(|_| INVALID)?;
                let m = m.parse::<u8>().map_err(|_| INVALID)?;
                require(h < 24 && m < 60)?;
                format!("builtins::CRON.schedule(\"0 {m} {h} * * *\")")
            }
            _ => return Err(INVALID),
        };
        let id = field(v, "id")?;
        let (name, path) = self.register("trigger", id)?;
        self.files.insert(path,format!("use agent360_sdk::{{WorkflowTrigger, builtins}};\n\n#[agent360_sdk::trigger(name = \"{id}\")]\npub(crate) fn {name}() -> WorkflowTrigger {{\n    {definition}\n}}\n"));
        self.lines
            .push(format!("triggered_workflow({name} => {target});"));
        Ok(())
    }
}
pub(super) fn generate(
    input: &Value,
    inventory: &Value,
    before: &str,
) -> Result<BTreeMap<String, String>> {
    let mut plan = Plan {
        inventory,
        seen: BTreeSet::new(),
        files: BTreeMap::new(),
        imports: vec![],
        lines: vec![],
    };
    match field(input, "kind")? {
        "agent" => plan.agent(&input["agent"], None)?,
        "route" => plan.route(input)?,
        _ => return Err(INVALID),
    }
    let next =
        agent360_sdk::sources::register_modules(before, &plan.files, plan.imports, plan.lines)
            .map_err(|_| INVALID)?;
    plan.files.insert(ENTRY.into(), next);
    Ok(plan.files)
}
