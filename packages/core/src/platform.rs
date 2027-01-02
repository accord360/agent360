//! Shared contracts for typed graph tasks and versioned state capabilities.
use crate::{Error, Result};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{marker::PhantomData, sync::Arc};

type Validator = dyn Fn(&Value) -> Result<()> + Send + Sync;
#[derive(Clone)]
pub struct Contract {
    pub name: String,
    validate: Arc<Validator>,
}
impl Contract {
    pub fn typed<T: DeserializeOwned>() -> Self {
        Self {
            name: std::any::type_name::<T>().into(),
            validate: Arc::new(|v| {
                serde_json::from_value::<T>(v.clone())
                    .map(|_| ())
                    .map_err(|e| Error(format!("contract violation: {e}")))
            }),
        }
    }
    pub fn validate(&self, value: &Value) -> Result<()> {
        (self.validate)(value)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionedState {
    pub revision: u64,
    pub value: Value,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StoreCaps {
    pub persistent: bool,
    pub fenced_revisions: bool,
}
/// Atomic snapshot capability. Scope is a structured caller-owned namespace.
/// compare_exchange(None) creates only; Some(revision) updates only that revision.
pub trait StateStore: Send + Sync {
    fn capabilities(&self) -> StoreCaps {
        StoreCaps::default()
    }
    /// Check expiry at the database write boundary after waiting for contention.
    fn commit_before(
        &self,
        _scope: &str,
        _key: &str,
        _revision: u64,
        _until_ms: u64,
        _value: Value,
    ) -> Result<u64> {
        Err(Error("fenced revisions unavailable".into()))
    }
    fn catalog(&self) -> Option<&dyn crate::catalog::CatalogStore> {
        None
    }
    fn list(&self, _scope: &str) -> Result<Vec<(String, VersionedState)>> {
        Err(Error("state enumeration capability unavailable".into()))
    }
    fn load(&self, scope: &str, key: &str) -> Result<Option<VersionedState>>;
    fn compare_exchange(
        &self,
        scope: &str,
        key: &str,
        expected: Option<u64>,
        value: Value,
    ) -> Result<u64>;
}

/// Ephemeral evidence about a single Call Agent attempt. The caller cannot
/// supply this bit through the wire or a restored checkpoint.
#[derive(Default, Debug)]
pub struct ModelAttempt {
    dispatched: std::sync::atomic::AtomicBool,
    rejected: std::sync::atomic::AtomicBool,
}
impl ModelAttempt {
    pub fn mark_dispatched(&self) {
        self.dispatched
            .store(true, std::sync::atomic::Ordering::Release)
    }
    pub fn reject_preflight(&self) {
        self.rejected
            .store(true, std::sync::atomic::Ordering::Release)
    }
    pub fn preflight_only(&self) -> bool {
        self.rejected.load(std::sync::atomic::Ordering::Acquire)
            && !self.dispatched.load(std::sync::atomic::Ordering::Acquire)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Invocation {
    /// Host-only scheduler handoff, consumed by the first checkpoint CAS.
    #[serde(skip)]
    pub checkpoint_fence: Option<(String, u64)>,
    /// A routing parent can only reduce the selected specialist's call budget.
    #[serde(skip)]
    pub network_limits: crate::TurnLimits,
    /// The host wrapped this agent input with selected history and memory.
    /// Never treat user-supplied JSON as a host envelope.
    #[serde(skip)]
    pub selected_context_envelope: bool,
    /// Host-local handoff for guarded conversation writes. Never recover from user data.
    #[serde(skip)]
    pub accepted_input: Option<Arc<std::sync::OnceLock<String>>>,
    /// Host-only, single-use evidence. Never rehydrate it from input or history.
    #[serde(skip)]
    pub review_evidence: Option<Arc<dyn std::any::Any + Send + Sync>>,
    #[doc(hidden)]
    #[serde(skip)]
    pub model_attempt: Option<Arc<ModelAttempt>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub placement_path: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_revision: Option<String>,
    #[serde(skip)]
    pub waiting_input: Arc<std::sync::atomic::AtomicBool>,
    #[serde(skip)]
    pub tool_answer: Option<Value>,
    #[serde(skip)]
    pub waiting_connection: Arc<std::sync::atomic::AtomicBool>,
    #[serde(skip)]
    pub waiting_child: Arc<std::sync::Mutex<Option<String>>>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub disabled_tools: std::collections::BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_remaining: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition_revision: Option<String>,
    #[serde(skip)]
    pub requested_result: Option<Value>,
    #[serde(skip)]
    pub history: Vec<crate::Message>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_surface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_thread: Option<String>,
    #[serde(default)]
    pub explicit_reply: bool,
    #[serde(default)]
    pub shared_reply: bool,
    #[serde(default)]
    pub content_stream: bool,
    /// Ephemeral limits scoped to the currently executing graph node.
    #[serde(skip)]
    pub step_parameters: std::collections::BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_generation: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_pin: Option<crate::catalog::git::RunPin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_graph: Option<serde_json::Value>,
    #[serde(skip)]
    pub model_override: Option<crate::catalog::ModelOverride>,
    #[serde(skip)]
    pub control: Option<crate::ExecutionControl>,
    #[serde(default)]
    pub deadline_unix_ms: Option<u64>,
    #[serde(default)]
    pub control_root: Option<String>,
    /// Live observer; deliberately excluded from persisted invocation state.
    #[serde(skip)]
    pub progress: Option<std::sync::Arc<dyn crate::ProgressSink>>,
    /// Each step attempt or isolated agent test owns its own collection.
    #[serde(skip)]
    pub agent_loops: Option<Arc<std::sync::Mutex<Vec<crate::AgentLoopRecord>>>>,
    /// Registration key can differ from the model loop's display name.
    #[serde(skip)]
    pub loop_agent: Option<String>,
    /// A presentation hint for this request, never replayed as identity.
    #[serde(skip)]
    pub request_locale: Option<String>,
    #[serde(skip)]
    pub trace: Option<crate::telemetry::TraceContext>,
    #[serde(default)]
    pub delegation: Vec<String>,
    #[serde(default)]
    pub durable: bool,
    #[serde(default)]
    pub workflow_stack: Vec<String>,
    pub application: String,
    pub caller: String,
    #[serde(default)]
    pub user_id: Option<String>,
    pub conversation: Option<String>,
    pub addressed_agent: Option<String>,
    pub author: Option<String>,
    pub run_id: String,
    pub step_id: String,
    #[serde(default)]
    pub attempt: u32,
    pub parent_step: Option<String>,
    #[serde(default)]
    #[serde(rename = "parent_run_id", alias = "parent_run")]
    pub parent_run: Option<String>,
    #[serde(default)]
    pub triggered_workflow_id: Option<String>,
    #[serde(default)]
    pub trigger_event_id: Option<String>,
}
impl Invocation {
    pub fn take_agent_loops(&self) -> Vec<crate::AgentLoopRecord> {
        self.agent_loops
            .as_ref()
            .and_then(|loops| loops.lock().ok())
            .map(|mut loops| std::mem::take(&mut *loops))
            .unwrap_or_default()
    }

    pub fn check_control(&self) -> Result<()> {
        if let Some(control) = &self.control {
            control.check()?;
        }
        if self
            .deadline_unix_ms
            .is_some_and(|at| crate::unix_time_ms() >= at)
        {
            return Err(crate::StopReason::DeadlineExceeded.error());
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ComponentCall {
    Agent {
        key: String,
    },
    Tool {
        key: String,
    },
    Workflow {
        key: String,
    },
    Model {
        provider: String,
        model: String,
    },
    Delegate {
        parent: String,
        target: String,
    },
    ConnectedApp {
        app: String,
        operation: String,
    },
    Mcp {
        server: String,
        tool: String,
    },
    Remember {
        agent: String,
    },
    FanOut {
        workflow: String,
        options: crate::FanOutOptions,
    },
    Delivery {
        sink: String,
    },
    NotificationBatch {
        sink: String,
    },
}
#[derive(Debug, Clone)]
pub enum TaskOutcome {
    Completed(Value),
    Awaiting { child_run: String },
    AwaitingChildren { child_runs: Vec<String> },
    Failed { error: String, output: Value },
}
pub trait StepHost: Send + Sync {
    /// Check both local and host-persisted stop requests before further work.
    fn check_run_control(&self, ctx: &Invocation) -> Result<()> {
        ctx.check_control()
    }
    fn allows_fact_tool(&self, _: &Invocation, _: &str, _: &str) -> bool {
        false
    }
    fn invoke_fact_tool(&self, _: &Invocation, _: &crate::ToolRequest) -> Result<Value> {
        Err(Error("memory tool unavailable".into()))
    }
    fn pin_review(&self, _: &Invocation, _: &Value) -> Result<()> {
        Err(Error("verified input unavailable".into()))
    }
    fn review_result(&self, _: &Invocation, _: &Value) -> Result<Value> {
        Err(Error("verified input unavailable".into()))
    }
    fn read_skill(&self, _: &Invocation, _: &str, _: Option<&str>) -> Result<String> {
        Err(Error("skill unavailable".into()))
    }
    fn services_ready(&self, _: &Invocation) -> Result<bool> {
        Ok(true)
    }
    fn record_use(&self, _: &Invocation, _: &ComponentCall) -> Result<()> {
        Ok(())
    }
    /// Record the tool proposal of a composing agent before dispatch, so an
    /// interrupted child cannot cause a different proposal on resume.
    fn reserve_call(&self, ctx: &Invocation, _target: &ComponentCall) -> Result<()> {
        ctx.check_control()
    }
    fn pin_program(&self, _: &Invocation, _: &crate::ToolRequest, _: &str) -> Result<()> {
        Err(Error("durable program storage unavailable".into()))
    }
    fn tool_answer(
        &self,
        _ctx: &Invocation,
        _request: &crate::ToolRequest,
        _prompt: &str,
        _schema: &Value,
        _approval: bool,
    ) -> Result<Value> {
        Err(Error("tool input requires a durable host".into()))
    }
    /// Durable stores must save the retry charge atomically with the approved plan.
    fn metered_tool_plan(
        &self,
        ctx: &Invocation,
        id: &str,
        write: Option<(&crate::ModelResponse, usize)>,
    ) -> Result<Option<(crate::ModelResponse, usize)>> {
        if write.is_some_and(|(_, cost)| cost != 1) {
            return Err(Error("host cannot persist retry charges".into()));
        }
        Ok(self
            .tool_plan(ctx, id, write.map(|(plan, _)| plan))?
            .map(|plan| (plan, 1)))
    }
    fn tool_plan(
        &self,
        _: &Invocation,
        _: &str,
        _: Option<&crate::ModelResponse>,
    ) -> Result<Option<crate::ModelResponse>> {
        Ok(None)
    }
    /// Only a scoped durable host may retain completed results across a pause.
    fn tool_result(
        &self,
        _: &Invocation,
        _: &crate::ToolRequest,
        _: Option<&Value>,
    ) -> Result<Option<Value>> {
        Err(Error("durable tool receipts unavailable".into()))
    }
    fn prior_tool(&self, _: &Invocation, _: &str) -> Result<Option<&dyn crate::Tool>> {
        Ok(None)
    }
    fn reply_capability(&self, _: &Invocation, _: bool) -> Result<bool> {
        Err(Error("no reply origin".into()))
    }
    fn reply_frame(&self, _: &Invocation, _: bool, _: Value) -> Result<()> {
        Err(Error("no content stream".into()))
    }
    fn finish_reply(&self, _: &Invocation, _: bool, _: Value) -> Result<Value> {
        Err(Error("no reply origin".into()))
    }
    fn step_parameters(
        &self,
        _workflow: &str,
        _node: &str,
        _context: &Invocation,
        defaults: std::collections::BTreeMap<String, u64>,
    ) -> Result<std::collections::BTreeMap<String, u64>> {
        Ok(defaults)
    }
    fn validate_step(
        &self,
        _workflow: &str,
        _node: &str,
        _field: &str,
        _value: &Value,
        _context: &Invocation,
    ) -> Result<()> {
        Ok(())
    }

    fn call(
        &self,
        target: &ComponentCall,
        input: Value,
        context: &Invocation,
    ) -> Result<TaskOutcome>;
}
/// Explicitly trusted pure handler with no host, credentials, or invocation context.
pub type IsolatedHandler = fn(Value) -> Result<Value>;
pub trait GraphTask: Send + Sync + std::any::Any {
    /// True only for a host-mediated generation operation with durable tool receipts.
    fn tracks_model_attempt(&self) -> bool {
        false
    }
    /// Durable bound on the number of true decisions from one Iterate guard.
    fn repeat_limit(&self) -> Option<(&str, usize)> {
        None
    }
    /// Only review consumers require a persisted producer reference before approval.
    fn requires_review_proof(&self) -> bool {
        false
    }
    fn retry_preflight(&self) -> bool {
        false
    }
    fn binding(&self) -> Option<&crate::composition::BindingContract> {
        None
    }
    /// Public integer settings. Each declared value is both the default and the upper bound.
    fn parameter_limits(&self) -> std::collections::BTreeMap<String, u64> {
        Default::default()
    }
    /// Known Rust types at the JSON boundary. Dynamic tasks may omit either.
    fn boundary_types(&self) -> (Option<&str>, Option<&str>) {
        (None, None)
    }

    /// Stable application-scoped identity, independent of the node name.
    fn definition_id(&self) -> Option<&str> {
        None
    }
    /// Additional contracts of the registered pure handler, also used outside a graph.
    fn isolated_contracts(&self) -> Option<(&Contract, &Contract)> {
        None
    }
    fn isolated_handler(&self) -> Option<IsolatedHandler> {
        None
    }

    fn references(&self) -> Vec<ComponentCall> {
        vec![]
    }
    fn execute(
        &self,
        input: Value,
        host: &dyn StepHost,
        context: &Invocation,
    ) -> Result<TaskOutcome>;
}
pub struct TypedTask<I, O, F> {
    execute: F,
    marker: PhantomData<fn(I) -> O>,
}
impl<I: DeserializeOwned, O: Serialize, F: Fn(I) -> Result<O> + Send + Sync> TypedTask<I, O, F> {
    pub fn new(execute: F) -> Self {
        Self {
            execute,
            marker: PhantomData,
        }
    }
}
impl<
    I: DeserializeOwned + 'static,
    O: Serialize + 'static,
    F: Fn(I) -> Result<O> + Send + Sync + 'static,
> GraphTask for TypedTask<I, O, F>
{
    fn boundary_types(&self) -> (Option<&str>, Option<&str>) {
        (
            Some(std::any::type_name::<I>()),
            Some(std::any::type_name::<O>()),
        )
    }
    fn execute(&self, input: Value, _: &dyn StepHost, _: &Invocation) -> Result<TaskOutcome> {
        let input =
            serde_json::from_value(input).map_err(|e| Error(format!("invalid step input: {e}")))?;
        serde_json::to_value((self.execute)(input)?)
            .map(TaskOutcome::Completed)
            .map_err(|e| Error(format!("invalid step output: {e}")))
    }
}
/// Narrow externally supplied MCP transport. Registration is not protocol conformance.
pub trait McpServer: Send + Sync {
    fn tools(&self) -> Result<Vec<crate::ToolDefinition>>;
    fn invoke(&self, tool: &str, arguments: Value, idempotency_key: &str) -> Result<Value>;
}

impl<T: StateStore + ?Sized> StateStore for Arc<T> {
    fn capabilities(&self) -> StoreCaps {
        (**self).capabilities()
    }
    fn commit_before(
        &self,
        scope: &str,
        key: &str,
        revision: u64,
        until_ms: u64,
        value: Value,
    ) -> Result<u64> {
        (**self).commit_before(scope, key, revision, until_ms, value)
    }
    fn catalog(&self) -> Option<&dyn crate::catalog::CatalogStore> {
        (**self).catalog()
    }
    fn list(&self, scope: &str) -> Result<Vec<(String, VersionedState)>> {
        (**self).list(scope)
    }
    fn load(&self, scope: &str, key: &str) -> Result<Option<VersionedState>> {
        (**self).load(scope, key)
    }
    fn compare_exchange(
        &self,
        scope: &str,
        key: &str,
        expected: Option<u64>,
        value: Value,
    ) -> Result<u64> {
        (**self).compare_exchange(scope, key, expected, value)
    }
}
impl<T: crate::RunStore + ?Sized> crate::RunStore for Arc<T> {
    fn state_store(&self) -> Option<&dyn StateStore> {
        (**self).state_store()
    }
    fn create(&self, run: crate::RunRecord) -> Result<()> {
        (**self).create(run)
    }
    fn get(&self, id: &str) -> Result<crate::RunRecord> {
        (**self).get(id)
    }
    fn save(&self, sequence: u64, run: crate::RunRecord) -> Result<()> {
        (**self).save(sequence, run)
    }
}

/// A call/result pair is one history item so trimming never splits the pair.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExchange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span_id: Option<String>,
    pub call_id: String,
    pub tool: String,
    pub arguments: Value,
    pub result: Option<Value>,
    pub error: Option<String>,
}
#[derive(Debug)]
pub struct ExecutionReport {
    pub result: Result<String>,
    pub tools: Vec<ToolExchange>,
}
