//! Private Studio test state. Nothing here is a live dispatch or a catalog write.
use crate::Application;
use agent360_core::{Error, Result, RunStore, StateStore};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
pub const TTL: u64 = 7 * 86400;
pub const MAX_TURNS: usize = 100;
pub const MAX_THREADS: usize = 20;
pub const DEADLINE: u64 = 60;
pub const MAX_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub instructions: String,
    pub model: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Scenario {
    pub first: String,
    pub follow_up: String,
    pub instruction: String,
    pub tool: String,
    pub arguments: Value,
    pub result: Value,
    pub initial: String,
    pub regression: String,
    pub correction: String,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Plan {
    pub scenario: Option<Scenario>,
    pub settings: Settings,
    pub generation: i64,
    pub release: String,
    pub identity: Value,
    pub models: Vec<String>,
    pub provider: Option<String>,
    pub input: Value,
    pub output: Value,
    pub tool_input: Option<Value>,
    pub tools: Vec<String>,
    pub history: usize,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields, rename_all = "lowercase")]
pub enum Mode {
    Published,
    Draft,
    Compare,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub event: String,
    pub text: String,
    pub revision: usize,
    pub mode: Mode,
    pub draft: Option<Settings>,
    #[serde(default)]
    pub external: bool,
    pub retry: Option<String>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Branch {
    pub id: String,
    pub side: String,
    pub settings: Settings,
    pub status: String,
    pub answer: Option<String>,
    pub reason: Option<String>,
    pub usage: Option<Value>,
    pub ms: Option<u64>,
    pub tools: Vec<String>,
    pub before: Value,
    pub after: Value,
    #[serde(default)]
    pub spans: Vec<Value>,
    pub events: Vec<Value>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Turn {
    #[serde(default)]
    pub sequence: u64,
    pub request: Request,
    pub started: u64,
    pub status: String,
    pub branches: Vec<Branch>,
    pub prefix: Vec<(String, String)>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Thread {
    pub id: String,
    pub expires: u64,
    pub plan: Plan,
    pub turns: Vec<Turn>,
}
pub fn conflict() -> Error {
    Error("catalog generation conflict".into())
}
pub fn invalid() -> Error {
    Error("invalid agent test".into())
}
pub fn missing() -> Error {
    Error("catalog resource not found".into())
}

impl Turn {
    pub fn pending(&self) -> bool {
        matches!(self.status.as_str(), "running" | "stopping")
    }
    pub fn end(&mut self, status: &str) {
        self.sequence += 1;
        self.status = status.into();
        for b in &mut self.branches {
            if b.status == "running" {
                b.status = status.into();
                b.events.push(json!({"stage":status}));
            }
        }
    }
}

impl Thread {
    pub fn pending(&self) -> bool {
        self.turns.last().is_some_and(Turn::pending)
    }
    pub fn fork(&self, run: &str, id: String, now: u64) -> Result<Self> {
        let mut copy = Self {
            id,
            expires: now + TTL,
            plan: self.plan.clone(),
            turns: vec![],
        };
        for t in &self.turns {
            let mut turn = t.clone();
            if let Some(branch) = turn
                .branches
                .iter()
                .find(|b| b.id == run && b.status == "completed")
                .cloned()
            {
                turn.branches = vec![branch];
                turn.status = "completed".into();
                copy.turns.push(turn);
                return Ok(copy);
            }
            if turn.branches.len() == 1 {
                copy.turns.push(turn)
            }
        }
        Err(missing())
    }
    // Return false on an idempotent replay. Only the CAS winner starts a worker.
    pub fn admit(&mut self, r: Request, now: u64, mut id: impl FnMut() -> String) -> Result<bool> {
        if let Some(old) = self.turns.iter().find(|t| t.request.event == r.event) {
            return if r == old.request {
                Ok(false)
            } else {
                Err(conflict())
            };
        }
        if self.pending() || self.turns.len() != r.revision || self.turns.len() >= MAX_TURNS {
            return Err(conflict());
        }
        if r.text.trim().is_empty()
            || r.text.len() > 8192
            || r.event.is_empty()
            || r.event.len() > 80
            || r.retry.as_ref().is_some_and(|prev| {
                !self
                    .turns
                    .iter()
                    .any(|t| &t.request.event == prev && t.request.text == r.text)
            })
        {
            return Err(invalid());
        }
        crate::agent_schema::validate("input", &self.plan.input, &r.text)?;
        let previous = self
            .turns
            .iter()
            .filter(|t| t.branches.len() == 1 && t.branches[0].status == "completed")
            .rev()
            .take(self.plan.history)
            .collect::<Vec<_>>();
        let memory = previous
            .first()
            .map(|t| t.branches[0].after.clone())
            .unwrap_or(Value::Null);
        let prefix = previous
            .into_iter()
            .rev()
            .map(|t| {
                (
                    t.request.text.clone(),
                    t.branches[0].answer.clone().unwrap_or_default(),
                )
            })
            .collect();
        let mut branches = vec![];
        let mut branch = |side: &str, settings: Settings| Branch {
            id: id(),
            side: side.into(),
            status: "running".into(),
            settings,
            answer: None,
            reason: None,
            usage: None,
            ms: None,
            tools: vec![],
            before: memory.clone(),
            after: memory.clone(),
            spans: vec![],
            events: vec![json!({"stage":"admitted","ms":0})],
        };
        if r.mode != Mode::Draft {
            branches.push(branch("Published", self.plan.settings.clone()))
        }
        if r.mode != Mode::Published {
            branches.push(branch("Draft", r.draft.clone().ok_or_else(invalid)?))
        }
        self.turns.push(Turn {
            sequence: 1,
            request: r,
            started: now,
            status: "running".into(),
            branches,
            prefix,
        });
        Ok(true)
    }
}

// One bounded, fenced document per owner and agent. The scope is derived by the host.
pub struct History<'a> {
    store: &'a dyn StateStore,
    scope: String,
}
pub type Threads = BTreeMap<String, Thread>;
impl History<'_> {
    pub fn update<T>(&self, now: u64, op: impl FnOnce(&mut Threads) -> Result<T>) -> Result<T> {
        let record = self.store.load(&self.scope, "threads")?;
        let revision = record.as_ref().map(|v| v.revision);
        let before = record.map(|v| v.value).unwrap_or(json!({}));
        let mut list: Threads = serde_json::from_value(before.clone()).map_err(|_| invalid())?;
        list.retain(|_, t| t.expires > now);
        for thread in list.values_mut() {
            if let Some(turn) = thread
                .turns
                .last_mut()
                .filter(|t| t.pending() && now >= t.started + DEADLINE)
            {
                turn.end("interrupted")
            }
        }
        let result = op(&mut list)?;

        if list.len() > MAX_THREADS {
            return Err(invalid());
        }
        let after = json!(list);
        if after != before {
            if after.to_string().len() > MAX_BYTES {
                return Err(invalid());
            }
            self.store
                .compare_exchange(&self.scope, "threads", revision, after)
                .map_err(|_| conflict())?;
        }
        Ok(result)
    }
}

impl<S: RunStore> Application<'_, S> {
    pub fn test_history(&self, owner: &str, agent: &str) -> Result<History<'_>> {
        Ok(History {
            store: self.runtime.store().state_store().ok_or_else(invalid)?,
            scope: json!([
                "studio-agent-tests-v1",
                self.workspace(),
                self.application_name(),
                owner,
                agent
            ])
            .to_string(),
        })
    }
    pub fn check_test_surface(&self, agent: &str, surface: &str) -> Result<()> {
        self.check_binding(agent, surface).map_err(|_| missing())
    }
    pub fn test_plan(&self, key: &str) -> Result<Plan> {
        let snapshot = self.snapshot(None)?;
        let get = |kind: &str| {
            snapshot
                .components
                .get(&format!("{kind}/{key}"))
                .ok_or_else(missing)
        };
        let agent = get("agent")?;
        if agent.config["internal"] != false
            || !self.settings.studio_model_providers.contains_key(key)
            || !matches!(
                self.agent_definition(key)?.policy.strategy,
                crate::AgentStrategy::DefaultLoop
            )
        {
            return Err(missing());
        }
        let model = get("model")?.config["model"]
            .as_str()
            .ok_or_else(invalid)?
            .to_string();
        let models = self.studio_models(key);
        if self.profile_set(key).is_none() && !models.contains(&model) {
            return Err(invalid());
        }
        let tools = agent
            .references
            .iter()
            .filter_map(|k| snapshot.components.get(k))
            .filter(|d| d.kind == "agent-tool" && d.config["enabled"] == true)
            .filter_map(|d| {
                d.references
                    .first()?
                    .strip_prefix("tool/")
                    .map(str::to_owned)
            })
            .collect();
        Ok(Plan {
            settings: Settings {
                model,
                instructions: get("prompt")?.config["text"]
                    .as_str()
                    .ok_or_else(invalid)?
                    .to_string(),
            },
            generation: snapshot.generation,
            release: snapshot.release.clone(),
            identity: json!({"pin":self.serving_release(),"build":option_env!("AGENT360_BUILD_DIGEST"),"agent":key,"profiles":self.model_profiles(key)}),
            models,
            tools,
            scenario: self.settings.test_scenarios.get(key).cloned(),
            tool_input: self
                .settings
                .test_scenarios
                .get(key)
                .and_then(|scenario| snapshot.components.get(&format!("tool/{}", scenario.tool)))
                .map(|t| t.config["input"].clone()),
            provider: self
                .settings
                .studio_model_providers
                .get(key)
                .filter(|p| self.providers.contains_key(*p))
                .cloned(),
            input: agent.config["input_schema"].clone(),
            output: agent.config["output_schema"].clone(),
            history: (get("memory")?.config["short_term_messages"]
                .as_u64()
                .unwrap_or(0) as usize)
                .min(16)
                / 2,
        })
    }
    pub fn validate_test(&self, key: &str, plan: &Plan, r: &Request) -> Result<()> {
        if self.test_plan(key)? != *plan {
            return Err(conflict());
        }
        if r.external {
            if r.mode != Mode::Draft {
                self.validate_test_model(key, &plan.settings.model)?;
            }
            if let Some(d) = &r.draft {
                self.validate_test_model(key, &d.model)?;
            }
        }
        if r.mode != Mode::Draft {
            self.resolve_profile(key, &plan.settings.model)?;
        }
        if (r.mode == Mode::Published) != r.draft.is_none() {
            return Err(invalid());
        }
        if let Some(d) = &r.draft {
            if d.instructions.trim().is_empty()
                || d.instructions.len() > 32768
                || !plan.models.contains(&d.model)
            {
                return Err(invalid());
            }
            self.validate_edit(
                plan.generation,
                &format!("prompt/{key}"),
                &json!({"text":d.instructions}),
            )?;
            if d.model != plan.settings.model {
                self.validate_edit(
                    plan.generation,
                    &format!("model/{key}"),
                    &json!({"model":d.model}),
                )?;
            }
        }
        Ok(())
    }
}

mod execution;
