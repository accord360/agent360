//! Reviewed, data-only workflow definitions over Agent360 state stores.
//! The trusted host supplies executable bindings, authorization and an optional runner.
use crate::{Error, Result, VerifiedCaller};
use agent360_core::{StateStore, unix_time_ms};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    sync::{Arc, Mutex},
};

mod execution;

mod validation;
pub use execution::{Answer, Replay, Start};

fn invalid() -> Error {
    Error("invalid workflow contract".into())
}
fn denied() -> Error {
    Error("workflow unavailable".into())
}
fn check(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err(invalid()) }
}
fn name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        && !matches!(s, "." | "..")
}
fn encode<T: Serialize>(v: &T) -> Result<Value> {
    serde_json::to_value(v).map_err(|_| invalid())
}
fn decode<T: DeserializeOwned>(v: Value) -> Result<T> {
    serde_json::from_value(v).map_err(|_| invalid())
}
fn validate(schema: &Value, v: &Value) -> Result<()> {
    check(
        v.to_string().len() <= 65536
            && crate::agent_schema::compile("workflow", schema)?.is_valid(v),
    )
}
fn object() -> Value {
    json!({})
}
fn empty_schema() -> Value {
    json!({"type":"object","additionalProperties":false})
}
fn default_limit() -> usize {
    128
}
fn native() -> String {
    "native".into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    ReadDefinition,
    Publish,
    Start,
    Inspect,
    Observe,
    Answer,
    Replay,
    Cancel,
    Execute,
    Schedule,
    History,
    Tick,
    Recover,
    ReadStep,
}
type Policy = dyn Fn(&str, Permission, &str) -> bool + Send + Sync;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retry {
    pub retries: u8,
    pub delay_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub id: String,
    pub version: String,
    pub input: Value,
    pub output: Value,
    #[serde(default = "empty_schema")]
    pub state: Value,
    #[serde(default)]
    pub retry: Retry,
    #[serde(default = "default_limit")]
    pub max_steps: usize,
    pub steps: Vec<Step>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "object")]
    pub metadata: Value,
    #[serde(default)]
    pub read: Set<String>,
    #[serde(default)]
    pub write: Set<String>,
    #[serde(default)]
    pub retry: Option<Retry>,
    #[serde(default)]
    pub on_failure: Option<Value>,
    pub op: Op,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    Call {
        binding: String,
    },
    Map {
        fields: Map<String, String>,
    },
    Ask {
        prompt: Value,
        answer: Value,
    },
    Sleep {
        delay_ms: u64,
    },
    SleepUntil {
        at_ms: u64,
    },
    Child {
        workflow: String,
    },
    Branch {
        paths: Vec<Path>,
        #[serde(default)]
        ordered_overwrite: Set<String>,
    },
    Each {
        body: Vec<Step>,
        concurrency: usize,
        limit: usize,
    },
    Repeat {
        body: Vec<Step>,
        pointer: String,
        equals: Value,
        until: bool,
        limit: usize,
    },
    Exit,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Path {
    pub id: String,
    #[serde(default)]
    pub always: bool,
    #[serde(default)]
    pub pointer: String,
    #[serde(default)]
    pub equals: Value,
    pub steps: Vec<Step>,
}

/// Host-defined operations are the only executable values. Effects cannot be declared pure by a remote author.
pub enum Outcome {
    Complete(Value),
    Exit(Value),
    Retry,
    Fail,
    PolicyStop,
    Question { prompt: Value, schema: Value },
}
pub struct Context<'a> {
    pub run: &'a str,
    pub subject: &'a str,
    pub path: &'a str,
    pub deadline_ms: u64,
    pub attempt: u32,
    pub metadata: &'a Value,
    pub answers: &'a [Value],
    fields: Value,
    writes: &'a Set<String>,
    schema: &'a Value,
    changes: Map<String, Value>,
    progress: &'a dyn Fn(Value) -> Result<()>,
}
impl Context<'_> {
    pub fn state(&self) -> &Value {
        &self.fields
    }
    pub fn progress(&self, data: Value) -> Result<()> {
        (self.progress)(data)
    }
    pub fn set_state(&mut self, v: Value) -> Result<()> {
        check(v.as_object().is_some_and(|m| m.len() == self.writes.len()))?;
        self.update_state(v)
    }
    pub fn update_state(&mut self, v: Value) -> Result<()> {
        let patch = v.as_object().ok_or_else(invalid)?;
        for (k, val) in patch {
            check(self.writes.contains(k))?;
            validate(&self.schema["properties"][k], val)?;
        }
        for (k, val) in patch {
            self.fields[k] = val.clone();
            self.changes.insert(k.clone(), val.clone());
        }
        Ok(())
    }
}
type Handler = dyn Fn(Value, &mut Context<'_>) -> Result<Outcome> + Send + Sync;
pub struct Binding {
    version: String,
    input: Value,
    output: Value,
    pure: bool,
    call: Arc<Handler>,
}
impl Binding {
    pub fn new(
        version: &str,
        input: Value,
        output: Value,
        pure: bool,
        call: impl Fn(Value, &mut Context<'_>) -> Result<Outcome> + Send + Sync + 'static,
    ) -> Self {
        Self {
            version: version.into(),
            input,
            output,
            pure,
            call: Arc::new(call),
        }
    }
    pub fn typed<
        I: DeserializeOwned + schemars::JsonSchema,
        O: Serialize + schemars::JsonSchema,
    >(
        version: &str,
        pure: bool,
        f: impl Fn(I, &mut Context<'_>) -> Result<O> + Send + Sync + 'static,
    ) -> Result<Self> {
        let schema = |v: schemars::Schema| -> Result<Value> {
            let mut s = encode(&v)?;
            s.as_object_mut().ok_or_else(invalid)?.remove("$schema");
            Ok(s)
        };
        Ok(Self::new(
            version,
            schema(schemars::schema_for!(I))?,
            schema(schemars::schema_for!(O))?,
            pure,
            move |v, c| Ok(Outcome::Complete(encode(&f(decode(v)?, c)?)?)),
        ))
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ready,
    Running,
    Suspended,
    Waiting,
    Succeeded,
    Failed,
    Cancelled,
    PolicyStop,
    Uncertain,
}
impl Status {
    pub fn terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded | Self::Failed | Self::Cancelled | Self::PolicyStop | Self::Uncertain
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Question {
    pub prompt: Value,
    pub schema: Value,
    pub revision: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub sequence: u64,
    pub path: String,
    pub kind: String,
    pub time_ms: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub id: String,
    pub workflow: String,
    pub version: String,
    pub status: Status,
    pub parent: Option<(String, u64, String)>,
    pub input: Value,
    pub state: Value,
    pub output: Option<Value>,
    pub error: Option<String>,
    pub revision: u64,
    pub questions: Map<String, Question>,
    pub wakes: Map<String, u64>,
    pub results: Map<String, Value>,
    pub selections: Map<String, Vec<String>>,
    pub attempts: Map<String, u32>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page {
    pub events: Vec<Event>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub progress: Vec<(Event, Value)>,
    pub cursor: u64,
    pub gap: bool,
    pub snapshot: Snapshot,
}

#[derive(Clone, Serialize, Deserialize)]
struct Plan {
    workflow: String,
    defs: Map<String, Definition>,
    versions: Map<String, String>,
    runner: String,
    release: String,
}
#[derive(Clone, Serialize, Deserialize, Default)]
struct Record {
    input: Value,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    output: Option<Value>,
    before: Value,
    #[serde(default)]
    written: Set<String>,
    after: Value,
    answers: Vec<Value>,
    question: Option<Question>,
    wake: Option<u64>,
    attempts: u32,
    order: u64,
    exit: bool,
    uncertain: bool,
    selected: Option<Vec<String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    override_input: Option<Value>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Run {
    format: u8,
    owner: String,
    id: String,
    plan: Plan,
    deadline: u64,
    lease: u64,
    status: Status,
    initial: Value,
    input: Value,
    state: Value,
    output: Option<Value>,
    error: Option<String>,
    records: Map<String, Record>,
    events: Vec<Event>,
    parent: Option<(String, u64, String)>,
}
impl Run {
    fn event(&mut self, path: &str, kind: &str) {
        let sequence = self.events.last().map_or(1, |e| e.sequence + 1);
        self.events.push(Event {
            sequence,
            path: path.into(),
            kind: kind.into(),
            time_ms: unix_time_ms(),
        });
        if self.events.len() > 256 {
            self.events.remove(0);
        }
    }
    fn root(&self) -> &Definition {
        &self.plan.defs[&self.plan.workflow]
    }
}
/// Runners are trusted deployment bindings. They must execute synchronously under the supplied fence.
pub trait Runner: Send + Sync {
    fn version(&self) -> &str;
    fn supports(&self, capability: &str) -> bool;
    fn execute(
        &self,
        run: &str,
        path: &str,
        deadline_ms: u64,
        task: &mut dyn FnMut() -> Result<Outcome>,
    ) -> Result<Outcome>;
}
type Observer = dyn Fn(&str, &Event, Option<&Value>) -> Result<()> + Send + Sync;
pub struct Engine {
    db: Arc<dyn StateStore>,
    scope: String,
    release: String,
    bindings: Map<String, Binding>,
    policy: Arc<Policy>,
    timer: Arc<dyn Fn() -> u64 + Send + Sync>,
    runners: Map<String, Arc<dyn Runner>>,
    observers: Vec<Arc<Observer>>,
    listeners: Mutex<Vec<std::sync::Weak<Inbox>>>,
}
impl Engine {
    pub fn new(
        db: Arc<dyn StateStore>,
        application: &str,
        release: &str,
        policy: impl Fn(&str, Permission, &str) -> bool + Send + Sync + 'static,
    ) -> Result<Self> {
        check(
            name(application)
                && name(release)
                && (!db.capabilities().persistent || db.capabilities().fenced_revisions),
        )?;
        Ok(Self {
            db,
            scope: format!("workflows-v1:{application}"),
            release: release.into(),
            bindings: Map::new(),
            policy: Arc::new(policy),
            timer: Arc::new(unix_time_ms),
            runners: Map::new(),
            observers: Vec::new(),
            listeners: Mutex::default(),
        })
    }
    /// Host timer used solely for sleeps and retry delays. Lease and admission
    /// deadlines always use the actual wall clock.
    pub fn timer_clock(&mut self, clock: impl Fn() -> u64 + Send + Sync + 'static) {
        self.timer = Arc::new(clock);
    }
    pub fn bind(&mut self, id: &str, b: Binding) -> Result<()> {
        check(name(id) && name(&b.version) && !self.bindings.contains_key(id))?;
        for s in [&b.input, &b.output] {
            crate::agent_schema::compile("binding", s)?;
        }
        self.bindings.insert(id.into(), b);
        Ok(())
    }
    pub fn runner(&mut self, id: &str, r: Arc<dyn Runner>) -> Result<()> {
        check(name(id) && id != "native" && name(r.version()) && !self.runners.contains_key(id))?;
        self.runners.insert(id.into(), r);
        Ok(())
    }
    pub fn on_event(
        &mut self,
        f: impl Fn(&str, &Event, Option<&Value>) -> Result<()> + Send + Sync + 'static,
    ) {
        self.observers.push(Arc::new(f));
    }
    fn notify(&self, id: &str, e: &Event, data: Option<&Value>) {
        if let Some(payload) = data
            && let Ok(listeners) = self.listeners.lock()
        {
            for inbox in listeners.iter().filter_map(std::sync::Weak::upgrade) {
                if inbox.run == id
                    && let Ok(mut pending) = inbox.pending.lock()
                    && pending.len() < 16
                {
                    pending.push((e.clone(), payload.clone()));
                }
            }
        }
        for listener in &self.observers {
            let _ =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| listener(id, e, data)));
        }
    }
    fn allow(&self, who: &str, p: Permission, id: &str) -> Result<()> {
        if (self.policy)(who, p, id) {
            Ok(())
        } else {
            Err(denied())
        }
    }
    fn load(&self, id: &str) -> Result<(u64, Run)> {
        check(name(id))?;
        let v = self
            .db
            .load(&self.scope, &format!("run:{id}"))?
            .ok_or_else(denied)?;
        let run: Run = decode(v.value)?;
        check(run.format == 1 && run.id == id && run.plan.defs.contains_key(&run.plan.workflow))?;
        Ok((v.revision, run))
    }
    fn save(&self, r: &Run, revision: Option<u64>, fence: Option<u64>) -> Result<u64> {
        let key = format!("run:{}", r.id);
        let data = encode(r)?;
        check(data.to_string().len() <= 8 * 1024 * 1024)?;
        if let (Some(rev), Some(deadline)) = (revision, fence) {
            check(unix_time_ms() < deadline)?;
            if self.db.capabilities().fenced_revisions {
                return self
                    .db
                    .commit_before(&self.scope, &key, rev, deadline, data);
            }
        }
        self.db.compare_exchange(&self.scope, &key, revision, data)
    }
}
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

mod schedules;
pub use schedules::*;

mod bridge;

struct Inbox {
    run: String,
    pending: Mutex<Vec<(Event, Value)>>,
}
/// Per-connection transient progress. Dropping the subscription discards its inbox.
pub struct Subscription {
    engine: Arc<Engine>,
    inbox: Arc<Inbox>,
    caller: VerifiedCaller,
}
impl Engine {
    pub fn subscribe(self: &Arc<Self>, who: &VerifiedCaller, id: &str) -> Result<Subscription> {
        self.observe(who, id, 0)?;
        let mut listeners = self.listeners.lock().map_err(|_| invalid())?;
        listeners.retain(|w| w.strong_count() > 0);
        check(listeners.len() < 256)?;
        let inbox = Arc::new(Inbox {
            run: id.to_owned(),
            pending: Mutex::default(),
        });
        listeners.push(Arc::downgrade(&inbox));
        Ok(Subscription {
            engine: self.clone(),
            inbox,
            caller: who.clone(),
        })
    }
}
impl Subscription {
    pub fn page(&self, after: u64) -> Result<Page> {
        let progress = std::mem::take(&mut *self.inbox.pending.lock().map_err(|_| invalid())?);
        let mut page = self.engine.observe(&self.caller, &self.inbox.run, after)?;
        for (event, _) in &progress {
            self.engine.allow(
                self.caller.id(),
                Permission::ReadStep,
                &format!("{}/{}", self.inbox.run, event.path),
            )?;
        }
        page.progress = progress;
        Ok(page)
    }
}
