//! Fluent composition over the existing application registry and workflow engine.
use crate::*;
use agent360_core::{FanOutReport, telemetry::TraceContext};
use serde::de::DeserializeOwned;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, Weak},
};
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

pub struct WorkflowBuilder {
    graph: Graph,
    duplicate: bool,
    explicit_contract: bool,
}
impl WorkflowBuilder {
    pub(crate) fn has_explicit_graph(&self) -> bool {
        self.explicit_contract || !self.graph.nodes.is_empty()
    }
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            graph: Graph {
                id: id.into(),
                version: "1".into(),
                start: String::new(),
                nodes: BTreeMap::new(),
                input: Contract::typed::<serde_json::Value>(),
                output: Contract::typed::<serde_json::Value>(),
                max_steps: 64,
            },
            duplicate: false,
            explicit_contract: false,
        }
    }
    pub fn version(mut self, v: impl Into<String>) -> Self {
        self.graph.version = v.into();
        self
    }
    pub fn contract<I: DeserializeOwned, O: DeserializeOwned>(mut self) -> Self {
        self.explicit_contract = true;
        self.graph.input = Contract::typed::<I>();
        self.graph.output = Contract::typed::<O>();
        self
    }
    pub fn max_steps(mut self, n: usize) -> Self {
        self.graph.max_steps = n;
        self
    }
    /// The first step is the entry point. Nodes retain explicit transitions and review policy.
    pub fn step(mut self, node: Node) -> Self {
        if self.graph.nodes.is_empty() {
            self.graph.start = node.id.clone();
        }
        self.duplicate |= self.graph.nodes.insert(node.id.clone(), node).is_some();
        self
    }
    pub fn steps(self, nodes: impl IntoIterator<Item = Node>) -> Self {
        nodes.into_iter().fold(self, Self::step)
    }
    pub fn compile(self) -> Result<VersionedPlan> {
        self.build()?.compile()
    }
    pub fn build(self) -> Result<Graph> {
        if self.duplicate {
            return Err(Error("duplicate workflow step".into()));
        }
        self.graph.validate()?;
        Ok(self.graph)
    }
}

pub(crate) const LOCAL: &str = "sdk-local";
#[derive(Default)]
struct Bindings {
    agents: Vec<BuiltAgent>,
    workflows: Vec<Graph>,
    memory: Option<Arc<dyn StateStore>>,
    surfaces: Vec<(String, ChatSurface)>,
    triggers: Vec<(String, Trigger)>,
    routes: Vec<TriggeredWorkflow>,
    messages: Vec<(MessageAgent<'static>, Graph)>,
    notifications: Vec<(String, NotificationRoute)>,
    deliveries: Vec<(String, Arc<dyn DeliverySink>)>,
    authorizer: Option<Arc<dyn Authorizer>>,
    runtime: RuntimeSettings,
}

pub struct ApplicationBuilder<S = MemoryRunStore> {
    bindings: Bindings,
    store: S,
    conversations: Arc<dyn StateStore>,
}
impl ApplicationBuilder {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            bindings: Bindings {
                runtime: RuntimeSettings {
                    application: name.into(),
                    ..Default::default()
                },
                ..Default::default()
            },
            store: MemoryRunStore::default(),
            conversations: Arc::new(MemoryRunStore::default()),
        }
    }
}
impl<S: RunStore + 'static> ApplicationBuilder<S> {
    pub(crate) fn run_store<T: RunStore + 'static>(self, store: T) -> ApplicationBuilder<T> {
        ApplicationBuilder {
            bindings: self.bindings,
            store,
            conversations: self.conversations,
        }
    }
    /// Share the supplied database across checkpoints and scoped conversation records.
    pub fn storage<T: RunStore + StateStore + 'static>(
        self,
        store: Arc<T>,
    ) -> ApplicationBuilder<Arc<T>> {
        ApplicationBuilder {
            bindings: self.bindings,
            store: store.clone(),
            conversations: store,
        }
    }
    pub fn memory(mut self, store: Arc<dyn StateStore>) -> Self {
        self.bindings.memory = Some(store);
        self
    }
    pub fn authorizer(mut self, policy: impl Authorizer + 'static) -> Self {
        self.bindings.authorizer = Some(Arc::new(policy));
        self
    }
    pub fn operator(mut self, id: impl Into<String>) -> Self {
        self.bindings.runtime.operators.insert(id.into());
        self
    }
    pub fn run_timeout_ms(mut self, limit: Option<u64>) -> Self {
        self.bindings.runtime.run_timeout_ms = limit;
        self
    }
    pub fn notification_sink(mut self, name: impl Into<String>, route: NotificationRoute) -> Self {
        self.bindings.notifications.push((name.into(), route));
        self
    }
    pub fn delivery_sink(mut self, name: impl Into<String>, sink: Arc<dyn DeliverySink>) -> Self {
        self.bindings.deliveries.push((name.into(), sink));
        self
    }
    pub fn release(mut self, value: impl Into<String>) -> Self {
        self.bindings.runtime.release = value.into();
        self
    }
    pub fn agent(mut self, agent: BuiltAgent) -> Self {
        self.bindings.agents.push(agent);
        self
    }
    /// Install an inbound agent, its permitted surfaces and its message workflow together.
    pub fn on_message(mut self, agent: MessageAgent<'static>, graph: Graph) -> Self {
        self.bindings.messages.push((agent, graph));
        self
    }
    pub fn workflow(mut self, graph: Graph) -> Self {
        self.bindings.workflows.push(graph);
        self
    }
    pub fn surface(mut self, name: impl Into<String>, surface: ChatSurface) -> Self {
        self.bindings.surfaces.push((name.into(), surface));
        self
    }
    pub fn trigger(mut self, name: impl Into<String>, trigger: Trigger) -> Self {
        self.bindings.triggers.push((name.into(), trigger));
        self
    }
    pub fn route(mut self, route: TriggeredWorkflow) -> Self {
        self.bindings.routes.push(route);
        self
    }

    /// Finish with the regular typed configuration for custom adapters, tasks or sinks.
    pub fn into_config(self) -> Result<ApplicationConfig<'static, S>> {
        let b = self.bindings;
        if b.runtime.application.trim().is_empty() || b.runtime.release.trim().is_empty() {
            return Err(Error("application and release must be nonempty".into()));
        }
        let mut c = ApplicationConfig::new(self.store);
        c.runtime = b.runtime;
        c.authorizer = b.authorizer;
        c.notification_sinks = b.notifications;
        c.delivery_sinks = b.deliveries;
        c.conversation_store = Some(self.conversations);
        c.memory_store = b.memory;
        c.surfaces = b.surfaces;
        c.triggers = b.triggers;
        c.triggered_workflows = b.routes;
        c.workflows = b.workflows.into_iter().map(|g| (g.id.clone(), g)).collect();
        for (agent, graph) in b.messages {
            agent.on_message(&mut c, graph)?;
        }
        if !b.agents.is_empty() {
            c.surfaces.push((LOCAL.into(), ChatSurface::Web));
            c.triggers.push((LOCAL.into(), Trigger::UserMessage));
        }
        for mut a in b.agents {
            if a.agent.policy.long_term.is_some() && c.memory_store.is_none() {
                return Err(Error("long-term chat requires a memory backend".into()));
            }
            let key = a.agent.name.clone();
            a.agent.policy.surfaces.insert(LOCAL.into());
            let id = format!("sdk-chat-{key}");
            let graph = WorkflowBuilder::new(&id)
                .contract::<String, String>()
                .step(Node {
                    id: "answer".into(),
                    version: "1".into(),
                    input: Input::Root,
                    output: Contract::typed::<String>(),
                    task: Arc::new(tasks::CallTask(ComponentCall::Agent { key: key.clone() })),
                    next: Transition::End,
                    effect: Effect::Reconcile,
                    reviewer: None,
                })
                .build()?;
            c.workflows.push((id.clone(), graph));
            c.triggered_workflows.push(TriggeredWorkflow {
                trigger: LOCAL.into(),
                target: Some(key),
                workflow: id,
                translate: Ok,
            });
            c.agents.push(a.registration());
        }
        Ok(c)
    }
    pub fn build(self) -> Result<Host<S>> {
        Host::from_config(self.into_config()?)
    }
}

/// All local agents on the same principal's thread share its conversation.
type ThreadKey = (String, String);
#[derive(Default)]
struct SessionGates(Mutex<BTreeMap<ThreadKey, Weak<AsyncMutex<()>>>>);
impl SessionGates {
    fn gate(&self, caller: &VerifiedCaller, thread: &str) -> Result<Arc<AsyncMutex<()>>> {
        let mut gates = self
            .0
            .lock()
            .map_err(|_| Error("session gate unavailable".into()))?;
        let key = (caller.id().to_owned(), thread.to_owned());
        if let Some(gate) = gates.get(&key).and_then(Weak::upgrade) {
            return Ok(gate);
        }
        gates.retain(|_, gate| gate.strong_count() != 0);
        let gate = Arc::new(AsyncMutex::new(()));
        gates.insert(key, Arc::downgrade(&gate));
        Ok(gate)
    }
}

/// An owned application shared by scoped sessions and authorized run handles.
pub struct Host<S>(Arc<Application<'static, S>>, SessionGates);
impl<S: RunStore + 'static> Host<S> {
    pub fn from_config(config: ApplicationConfig<'static, S>) -> Result<Self> {
        if config.memory_store.is_none()
            && config
                .agents
                .iter()
                .any(|a| a.agent().policy.long_term.is_some())
        {
            return Err(Error("long-term chat requires a memory backend".into()));
        }
        Ok(Self(
            Arc::new(Application::from_config(config)?),
            SessionGates::default(),
        ))
    }
    /// Pass the same configured application to HTTP or CLI adapters.
    pub fn shared_application(&self) -> Arc<Application<'static, S>> {
        self.0.clone()
    }
    /// Build a discovery view using grants supplied by the trusted embedding host.
    pub fn registry(&self, scope: DiscoveryScope<'_>) -> Registry {
        self.0.registry(scope)
    }
    pub fn application(&self) -> &Application<'static, S> {
        &self.0
    }
    pub fn session(
        &self,
        key: &str,
        caller: VerifiedCaller,
        thread: impl Into<String>,
    ) -> Result<Session<S>> {
        self.chat(key, caller, thread)
    }
    pub fn chat(
        &self,
        key: &str,
        caller: VerifiedCaller,
        thread: impl Into<String>,
    ) -> Result<Chat<S>> {
        let thread = thread.into();
        if thread.trim().is_empty() || !self.0.has_chat_triggered_workflow(key, LOCAL, LOCAL) {
            return Err(Error(
                "chat requires a registered agent and nonempty thread".into(),
            ));
        }
        Ok(Chat {
            gate: self.1.gate(&caller, &thread)?,
            busy: BusyPolicy::Queue,
            app: self.0.clone(),
            agent: key.into(),
            caller,
            thread,
        })
    }
    pub fn run_handle(&self, id: impl Into<String>, caller: VerifiedCaller) -> RunHandle<S> {
        RunHandle {
            app: self.0.clone(),
            id: id.into(),
            caller,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BusyPolicy {
    #[default]
    Queue,
    Reject,
}

/// A caller-bound local conversation. Legacy Chat handles participate in the same queue.
pub type Session<S> = Chat<S>;

pub struct Chat<S> {
    gate: Arc<AsyncMutex<()>>,
    busy: BusyPolicy,
    app: Arc<Application<'static, S>>,
    agent: String,
    caller: VerifiedCaller,
    thread: String,
}
impl<S: RunStore + 'static> Chat<S> {
    pub fn busy_policy(mut self, policy: BusyPolicy) -> Self {
        self.busy = policy;
        self
    }
    fn event(&self, input: String, event_id: String) -> Result<IncomingEvent> {
        if event_id.trim().is_empty() {
            return Err(Error("session request ID must not be blank".into()));
        }
        let event = IncomingEvent {
            trigger: LOCAL.into(),
            event_id,
            target: Some(self.agent.clone()),
            surface: Some(LOCAL.into()),
            thread: Some(self.thread.clone()),
            conversation: None,
            payload: serde_json::Value::String(input),
        };
        // Deny before observing contention. Dispatch checks again after queueing.
        self.app
            .authorize(&self.caller, event.dispatch_operation())?;
        Ok(event)
    }
    async fn acquire(&self) -> Option<OwnedMutexGuard<()>> {
        match self.busy {
            BusyPolicy::Queue => Some(self.gate.clone().lock_owned().await),
            BusyPolicy::Reject => self.gate.clone().try_lock_owned().ok(),
        }
    }
    async fn dispatch(
        &self,
        event: IncomingEvent,
        guard: OwnedMutexGuard<()>,
    ) -> Result<DispatchResult> {
        let app = self.app.clone();
        let caller = self.caller.clone();
        builder::blocking(move || {
            // The blocking worker may outlive a dropped SDK future.
            let _guard = guard;
            app.dispatch(event, &caller, None)
        })
        .await
    }
    /// Retry with the same key and text to recover the original run identity.
    pub async fn submit(
        &self,
        input: impl Into<String>,
        request_id: impl Into<String>,
    ) -> Result<String> {
        let event = self.event(input.into(), request_id.into())?;
        if let Some(guard) = self.acquire().await {
            return Ok(self.dispatch(event, guard).await?.run.id);
        }
        // A retry of an already accepted send does not compete for the thread.
        let app = self.app.clone();
        let caller = self.caller.clone();
        builder::blocking(move || {
            app.accepted_chat_run(&event, &caller)?
                .ok_or_else(|| Error("session busy".into()))
        })
        .await
    }
    pub async fn send(&mut self, input: impl Into<String>) -> Result<DispatchResult> {
        let event = self.event(input.into(), TraceContext::fresh().trace_id)?;
        let guard = self
            .acquire()
            .await
            .ok_or_else(|| Error("session busy".into()))?;
        self.dispatch(event, guard).await
    }
    pub async fn prompt(&mut self, input: impl Into<String>) -> Result<String> {
        let run = self.send(input).await?.run;
        if run.status != RunStatus::Succeeded {
            return Err(Error(format!(
                "chat run {} ended with {:?}",
                run.id, run.status
            )));
        }
        run.output
            .and_then(|v| v.as_str().map(str::to_owned))
            .ok_or_else(|| Error("expected chat text".into()))
    }
}

/// Transient background notifications derived solely from authorized committed state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkSignal {
    Queued,
    Running,
    Waiting { questions: Vec<String> },
    Completed,
    Failed,
    Cancelled,
    HistoryGap,
}
pub struct RunHandle<S> {
    app: Arc<Application<'static, S>>,
    id: String,
    caller: VerifiedCaller,
}
impl<S: RunStore + 'static> RunHandle<S> {
    pub fn tool_questions(&self) -> Result<Vec<ToolQuestion>> {
        self.app.tool_questions(&self.id, &self.caller)
    }
    pub fn answer_tool(&self, answer: ToolAnswer) -> Result<GraphRun> {
        self.app.answer_tool(&self.id, &self.caller, answer)
    }
    pub fn output(&self, after: Option<OutputCursor>) -> Result<OutputPage> {
        self.app.observe_output(&self.id, &self.caller, after)
    }
    /// Follow committed reply frames until completion, human input or a gap.
    /// Returning false detaches this reader only.
    pub async fn follow_output(
        &self,
        mut cursor: Option<OutputCursor>,
        mut receive: impl FnMut(OutputPage) -> bool,
    ) -> Result<()> {
        loop {
            let app = self.app.clone();
            let id = self.id.clone();
            let caller = self.caller.clone();
            let page =
                crate::builder::blocking(move || app.observe_output(&id, &caller, cursor)).await?;
            let stop = page.gap || page.idle();
            let wait = !page.has_more;
            cursor = Some(page.cursor.clone());
            if (stop || !page.frames.is_empty()) && !receive(page) {
                return Ok(());
            }
            if stop {
                return Ok(());
            }
            if wait {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        }
    }
    /// Notify one subscribed caller when background work changes state. Reattach
    /// after a human decision with the returned cursor. No notification writes memory.
    pub async fn follow_work(
        &self,
        mut cursor: Option<OutputCursor>,
        mut notify: impl FnMut(WorkSignal) -> bool,
    ) -> Result<OutputCursor> {
        let mut last = None;
        loop {
            let app = self.app.clone();
            let id = self.id.clone();
            let caller = self.caller.clone();
            let page =
                crate::builder::blocking(move || app.observe_output(&id, &caller, cursor)).await?;
            let stop = page.gap || page.idle();
            let signal = if page.gap {
                WorkSignal::HistoryGap
            } else if page.has_more {
                cursor = Some(page.cursor);
                continue;
            } else {
                match page.status {
                    RunStatus::Queued => WorkSignal::Queued,
                    RunStatus::Running => WorkSignal::Running,
                    RunStatus::WaitingForInput
                    | RunStatus::WaitingForApproval
                    | RunStatus::Paused => WorkSignal::Waiting {
                        questions: page.pending,
                    },
                    RunStatus::Succeeded => WorkSignal::Completed,
                    RunStatus::Failed => WorkSignal::Failed,
                    RunStatus::Cancelled => WorkSignal::Cancelled,
                }
            };
            if last.as_ref() != Some(&signal) && !notify(signal.clone()) || stop {
                return Ok(page.cursor);
            }
            last = Some(signal);
            cursor = Some(page.cursor);
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
    }
    pub fn observe(&self, after: Option<EventCursor>) -> Result<Observation> {
        self.app.observe_run(&self.id, &self.caller, after)
    }
    pub fn inspect(&self) -> Result<GraphRun> {
        self.app.inspect_run(&self.id, &self.caller)
    }
    pub fn cancel(&self) -> Result<GraphRun> {
        self.app.cancel_run(&self.id, &self.caller)
    }
    pub fn children(&self, offset: usize, limit: usize) -> Result<FanOutReport> {
        self.app.child_runs(&self.id, &self.caller, offset, limit)
    }
    pub fn retry_child(&self, child: &str) -> Result<GraphRun> {
        self.app.retry_child(&self.id, child, &self.caller)
    }
    pub fn decide(&self, step: &str, allow: bool) -> Result<GraphRun> {
        self.app.decide(&self.id, step, &self.caller, allow)?;
        self.app.resume_decision(&self.id, step, &self.caller)
    }
}
