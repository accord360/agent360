use crate::{Application, ComponentKind, constants};
use agent360_core::{
    Error, Invocation, Message, ModelRequest, Result, Role, RunStatus, RunStore, StateStore,
    telemetry,
};
use agent360_runtime::graph::GraphRun;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, str::FromStr, sync::Arc};

/// Construct only after the host application has verified its own user identity.
#[derive(Debug, Clone)]
pub struct VerifiedCaller {
    id: String,
    locale: Option<String>,
}
impl VerifiedCaller {
    pub fn new(id: impl Into<String>) -> Result<Self> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(Error("verified caller must not be blank".into()));
        }
        Ok(Self { id, locale: None })
    }
    /// An optional validated presentation preference. Never used as authority.
    pub fn with_locale(mut self, locale: &str) -> Result<Self> {
        if locale.len() > 16
            || !locale
                .split('-')
                .all(|s| (2..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic()))
        {
            return Err(Error("invalid request locale".into()));
        }
        self.locale = Some(locale.to_owned());
        Ok(self)
    }
    pub fn id(&self) -> &str {
        &self.id
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatSurface {
    Web,
    Slack,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Trigger {
    UserMessage,
    Webhook,
    Cron { expression: String },
}
impl Trigger {
    /// Check the same schedule contract during authoring and at host activation.
    pub fn validate(&self) -> Result<()> {
        if let Self::Cron { expression } = self {
            cron::Schedule::from_str(expression).map_err(|e| Error(e.to_string()))?;
        }
        Ok(())
    }
}
/// A workflow selected by a trigger and optional addressed agent, with payload translation.
pub struct TriggeredWorkflow {
    pub trigger: String,
    pub target: Option<String>,
    pub workflow: String,
    pub translate: fn(Value) -> Result<Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncomingEvent {
    pub trigger: String,
    pub event_id: String,
    pub target: Option<String>,
    pub surface: Option<String>,
    pub thread: Option<String>,
    pub conversation: Option<String>,
    pub payload: Value,
}
impl IncomingEvent {
    pub fn dispatch_operation(&self) -> crate::Operation {
        self.operation_for(&self.target)
    }
    fn operation_for(&self, target: &Option<String>) -> crate::Operation {
        crate::Operation::Dispatch {
            trigger: self.trigger.clone(),
            target: target.clone(),
            surface: self.surface.clone(),
            thread: self.thread.clone(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationMessage {
    pub id: String,
    pub target: String,
    pub author: String,
    pub content: Value,
    pub run_id: String,
    pub parent_step: Option<String>,
    #[serde(default)]
    pub author_user: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub application: String,
    pub caller: String,
    pub default_target: String,
    #[serde(default)]
    pub user_id: Option<String>,
    pub messages: Vec<ConversationMessage>,
    #[serde(default)]
    pub history: Vec<ConversationHistory>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConversationHistory {
    Message {
        message: ConversationMessage,
    },
    Tool {
        id: String,
        agent: String,
        run_id: String,
        step_id: String,
        #[serde(default)]
        attempt: u32,
        exchange: agent360_core::ToolExchange,
    },
}
// A tool call and result consume one indivisible slot in the window.
fn recent_history(
    items: Vec<ConversationHistory>,
    key: &str,
    limit: usize,
) -> Vec<ConversationHistory> {
    items
        .into_iter()
        .filter(|item| match item {
            ConversationHistory::Message { message } => {
                message.target == key || message.author == key
            }
            ConversationHistory::Tool { agent, .. } => agent == key,
        })
        .rev()
        .take(limit)
        .collect()
}
#[test]
fn trimming_history_keeps_whole_authorized_exchanges() {
    let pair = |agent: &str, n: u32| ConversationHistory::Tool {
        id: n.to_string(),
        agent: agent.into(),
        run_id: "r".into(),
        step_id: "s".into(),
        attempt: 1,
        exchange: agent360_core::ToolExchange {
            span_id: None,
            call_id: n.to_string(),
            tool: "check".into(),
            arguments: serde_json::json!({"n":n}),
            result: Some(serde_json::json!(n * 2)),
            error: None,
        },
    };
    let recent = recent_history(vec![pair("a", 1), pair("a", 2), pair("other", 3)], "a", 1);
    assert_eq!(recent.len(), 1);
    let ConversationHistory::Tool { exchange, .. } = &recent[0] else {
        panic!()
    };
    assert_eq!(exchange.arguments["n"], 2);
    assert_eq!(exchange.result, Some(serde_json::json!(4)));
}

type ToolInspection = fn(&str, &Value, bool) -> Option<Value>;
type ToolRedactor = dyn Fn(&mut agent360_core::ToolExchange) + Send + Sync;
#[derive(Clone)]
pub struct ToolHistoryPolicy {
    pub enabled: bool,
    pub keep_arguments: bool,
    pub keep_results: bool,
    pub redactor: Option<Arc<ToolRedactor>>,
}
impl std::fmt::Debug for ToolHistoryPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolHistoryPolicy")
            .field("enabled", &self.enabled)
            .field("keep_arguments", &self.keep_arguments)
            .field("keep_results", &self.keep_results)
            .field("has_redactor", &self.redactor.is_some())
            .finish()
    }
}
impl Default for ToolHistoryPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            keep_arguments: true,
            keep_results: true,
            redactor: None,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DispatchResult {
    pub run: GraphRun,
    pub conversation: Option<String>,
    pub messages: Vec<ConversationMessage>,
}
#[derive(Debug, Clone)]
pub enum AgentStrategy {
    DefaultLoop,
    Router { provider: String, model: String },
    Workflow { key: String },
}
#[derive(Debug, Clone)]
pub struct LongTermMemory {
    pub retention_seconds: u64,
    pub max_entries: usize,
    pub retrieve_limit: usize,
    pub write_after_reply: bool,
}
#[derive(Debug, Clone, Default)]
pub struct LoopPolicy {
    /// Explicitly approved projection of retained inputs and outputs for Studio only.
    pub inspect_tool_history: Option<ToolInspection>,
    pub hooks: crate::TurnHooks,
    pub metadata: serde_json::Value,
    pub errors: crate::ErrorProcessors,
    pub profiles: crate::ApprovedProfiles,
    pub facts: Option<crate::knowledge::FactPolicy>,
    pub working: Option<crate::knowledge::WorkingPolicy>,
    pub limits: crate::TurnLimits,
    pub tools: crate::ToolPolicy,
    pub processors: crate::Processors,
}
#[derive(Debug, Clone)]
pub struct AgentPolicy {
    pub execution: Box<LoopPolicy>,
    pub surfaces: BTreeSet<String>,
    /// Additional approved model IDs compatible with this provider and its options.
    pub studio_models: BTreeSet<String>,
    /// Developer-approved surface names requiring publication before use.
    pub optional_surfaces: BTreeSet<String>,
    pub allowed_subagents: BTreeSet<String>,
    pub short_term_messages: usize,
    /// Keep only the contiguous history of successful private turns from this origin.
    pub thread_scoped_history: bool,
    pub tool_history: ToolHistoryPolicy,
    pub long_term: Option<LongTermMemory>,
    pub strategy: AgentStrategy,
}
impl AgentPolicy {
    fn allows_surface(&self, name: &str) -> bool {
        self.surfaces.contains(name) || self.optional_surfaces.contains(name)
    }
}
impl Default for AgentPolicy {
    fn default() -> Self {
        Self {
            execution: Default::default(),
            surfaces: BTreeSet::new(),
            studio_models: BTreeSet::new(),
            optional_surfaces: BTreeSet::new(),
            allowed_subagents: BTreeSet::new(),
            short_term_messages: 0,
            thread_scoped_history: false,
            tool_history: ToolHistoryPolicy::default(),
            long_term: None,
            strategy: AgentStrategy::DefaultLoop,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub id: String,
    pub created_seconds: u64,
    pub content: String,
}
#[derive(Serialize, Deserialize)]
struct Receipt {
    #[serde(default)]
    service_pin: Option<crate::services::Pin>,
    #[serde(default)]
    release_pin: Option<crate::git::RunPin>,
    #[serde(default)]
    shared_reply: Option<bool>,
    #[serde(default)]
    trace: Option<telemetry::TraceContext>,
    #[serde(default)]
    generation: Option<i64>,
    workflow: String,
    workflow_version: String,
    release: String,
    run_id: String,
    conversation: Option<String>,
    input: Value,
    payload: Value,
}
/// Re-encode only a checkpoint belonging to this delivery and original graph.
pub fn upgrade_event(key: &str, value: Value, run: &GraphRun) -> Result<Value> {
    let invalid = || Error("event receipt does not match its original execution".into());
    let parts: [String; 7] = serde_json::from_str(key).map_err(|_| invalid())?;
    let r: Receipt = serde_json::from_value(value).map_err(|_| invalid())?;
    if parts[0] != run.context.application
        || parts[1].is_empty()
        || parts[2].is_empty()
        || parts[6].is_empty()
        || run
            .context
            .trigger_event_id
            .as_ref()
            .is_some_and(|id| id != &parts[6])
        || (r.service_pin.is_none() && run.context.caller != parts[1])
        || r.workflow != run.workflow
        || r.release != run.release
        || r.run_id != run.id
        || r.workflow_version != run.version
        || r.release_pin != run.context.release_pin
        || r.conversation != run.context.conversation
        || r.input != run.input
    {
        return Err(invalid());
    }
    serde_json::to_value(r).map_err(|_| invalid())
}

fn state_key(parts: &[&str]) -> String {
    serde_json::to_string(parts).expect("string tuple serialization")
}
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn mutate<T: Serialize + for<'de> Deserialize<'de>>(
    store: &dyn StateStore,
    scope: &str,
    key: &str,
    initial: impl Fn() -> T,
    edit: impl Fn(&mut T) -> Result<()>,
) -> Result<T> {
    for _ in 0..16 {
        let saved = store.load(scope, key)?;
        let mut state = match &saved {
            Some(s) => serde_json::from_value(s.value.clone()).map_err(|e| Error(e.to_string()))?,
            None => initial(),
        };
        edit(&mut state)?;
        match store.compare_exchange(
            scope,
            key,
            saved.as_ref().map(|s| s.revision),
            serde_json::to_value(&state).map_err(|e| Error(e.to_string()))?,
        ) {
            Ok(_) => return Ok(state),
            Err(e) if e.0 == "stale state revision" => {
                telemetry::metrics::retry(telemetry::DISPATCH);
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    Err(Error("state contention limit exceeded".into()))
}
impl<S: RunStore> Application<'_, S> {
    pub fn set_conversation_store(&mut self, store: Arc<dyn StateStore>) {
        self.conversations = Some(store)
    }
    pub fn set_memory_store(&mut self, store: Arc<dyn StateStore>) {
        self.memory = Some(store)
    }
    pub fn register_surface(&mut self, key: impl Into<String>, surface: ChatSurface) -> Result<()> {
        let key = key.into();
        if key.trim().is_empty() || self.surfaces.contains_key(&key) {
            return Err(Error("blank or duplicate surface".into()));
        }
        self.surfaces.insert(key, surface);
        Ok(())
    }
    pub fn register_trigger(&mut self, key: impl Into<String>, trigger: Trigger) -> Result<()> {
        let key = key.into();
        if key.trim().is_empty() || self.triggers.contains_key(&key) {
            return Err(Error("blank or duplicate trigger".into()));
        }
        trigger.validate()?;
        self.triggers.insert(key, trigger);
        Ok(())
    }
    /// Register one workflow for a unique (trigger, target) selection.
    pub fn register_triggered_workflow(
        &mut self,
        triggered_workflow: TriggeredWorkflow,
    ) -> Result<()> {
        let key = (
            triggered_workflow.trigger.clone(),
            triggered_workflow.target.clone(),
        );
        if self.triggered_workflows.contains_key(&key) {
            return Err(Error(
                "duplicate triggered workflow for trigger/agent".into(),
            ));
        }
        self.triggered_workflows.insert(key, triggered_workflow);
        Ok(())
    }
    pub(crate) fn persist_triggered_workflows(&self) -> Result<()> {
        for workflow in self.triggered_workflows.values() {
            self.triggered_workflow_identity(workflow)?;
        }
        Ok(())
    }
    fn triggered_workflow_identity(&self, workflow: &TriggeredWorkflow) -> Result<String> {
        self.triggered_identity_at(workflow, &self.settings.release)
    }
    fn triggered_identity_at(&self, workflow: &TriggeredWorkflow, release: &str) -> Result<String> {
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("trigger registration storage unavailable".into()))?;
        let key = serde_json::to_string(&(
            &self.settings.application,
            &workflow.trigger,
            &workflow.target,
            release,
        ))
        .map_err(|e| Error(e.to_string()))?;
        let definition = json!({"application":self.settings.application,"trigger":workflow.trigger,"target":workflow.target,"workflow":workflow.workflow,"workflow_version":self.workflow_at(&workflow.workflow,release,workflow.target.is_some())?.version,"release":release,"trigger_config":self.triggers.get(&workflow.trigger).ok_or_else(|| Error("trigger not found".into()))?});
        for _ in 0..16 {
            if let Some(saved) = store.load("triggered_workflows", &key)? {
                if saved.value["definition"] != definition {
                    return Err(Error(
                        "triggered workflow changed within a pinned release".into(),
                    ));
                }
                return saved.value["triggered_workflow_id"]
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| Error("stored triggered workflow has no identity".into()));
            }
            let id = telemetry::TraceContext::fresh().trace_id;
            let result = store.compare_exchange(
                "triggered_workflows",
                &key,
                None,
                json!({"triggered_workflow_id":id,"definition":definition}),
            );
            match result {
                Ok(_) => return Ok(id),
                Err(e) if e.0 == "stale state revision" => continue,
                Err(e) => return Err(e),
            }
        }
        Err(Error("trigger registration contention".into()))
    }
    /// Check whether a registered agent handles this user-message trigger and surface.
    pub fn has_chat_triggered_workflow(&self, agent: &str, surface: &str, trigger: &str) -> bool {
        matches!(self.triggers.get(trigger), Some(Trigger::UserMessage))
            && self
                .policy(agent)
                .is_some_and(|policy| policy.allows_surface(surface))
            && self
                .triggered_workflows
                .contains_key(&(trigger.into(), Some(agent.into())))
    }

    pub(crate) fn policy(&self, key: &str) -> Option<&AgentPolicy> {
        self.components
            .get(key)
            .and_then(|component| component.agent.as_ref())
            .map(|agent| &agent.policy)
    }
    pub(crate) fn validate_dispatch(&self) -> Result<()> {
        for policy in self
            .components
            .values()
            .filter_map(|component| component.agent.as_ref().map(|agent| &agent.policy))
        {
            if let Some(working) = &policy.execution.working {
                working.validate()?;
                if self.memory.is_none() {
                    return Err(Error("working memory requires a store".into()));
                }
            }
            if !policy.surfaces.is_disjoint(&policy.optional_surfaces)
                || policy
                    .surfaces
                    .iter()
                    .chain(&policy.optional_surfaces)
                    .any(|key| !self.surfaces.contains_key(key))
                || policy.allowed_subagents.iter().any(|key| {
                    !self
                        .components()
                        .iter()
                        .any(|c| c.key == key && c.kind == ComponentKind::Agent)
                })
            {
                return Err(Error("unresolved agent surface/subagent policy".into()));
            }
            match &policy.strategy {
                AgentStrategy::Router { provider, .. }
                    if !self.providers.contains_key(provider) =>
                {
                    return Err(Error("router provider not found".into()));
                }
                AgentStrategy::Workflow { key } if !self.workflows.contains_key(key) => {
                    return Err(Error("agent workflow not found".into()));
                }
                _ => {}
            }
        }
        for triggered_workflow in self.triggered_workflows.values() {
            let trigger = self
                .triggers
                .get(&triggered_workflow.trigger)
                .ok_or_else(|| Error("triggered workflow trigger not found".into()))?;
            let direct = matches!(trigger, Trigger::Webhook)
                && triggered_workflow.workflow
                    == format!("sdk.notify-group.{}", triggered_workflow.trigger)
                && self.sdk_plans.contains_key(&triggered_workflow.workflow);
            if !self.workflows.contains_key(&triggered_workflow.workflow) && !direct {
                return Err(Error(
                    "triggered workflow references a missing workflow".into(),
                ));
            }
            match trigger {
                Trigger::UserMessage => {
                    if !triggered_workflow.target.as_ref().is_some_and(|target| {
                        self.components()
                            .iter()
                            .any(|c| c.key == target && c.kind == ComponentKind::Agent)
                    }) {
                        return Err(Error(
                            "user-message triggered workflow requires a registered target agent"
                                .into(),
                        ));
                    }
                }
                _ if triggered_workflow.target.is_some() => {
                    return Err(Error(
                        "webhook/cron triggered workflow must not require an agent target".into(),
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub fn conversation(&self, caller: &VerifiedCaller, id: &str) -> Result<Conversation> {
        let store = self
            .conversations
            .as_deref()
            .ok_or_else(|| Error("conversation storage not configured".into()))?;
        let saved = store
            .load(
                constants::CONVERSATION_SCOPE,
                &state_key(&[&self.settings.application, caller.id(), id]),
            )?
            .ok_or_else(|| Error("conversation not found in caller scope".into()))?;
        serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))
    }
    /// Explicit linking is a host operation after verifying the same caller's identities.
    pub fn link_surface(
        &self,
        caller: &VerifiedCaller,
        conversation: &str,
        surface: &str,
        thread: &str,
    ) -> Result<()> {
        self.conversation(caller, conversation)?;
        if !self.surfaces.contains_key(surface) {
            return Err(Error("surface not found".into()));
        }
        let store = self
            .conversations
            .as_deref()
            .ok_or_else(|| Error("conversation storage not configured".into()))?;
        let key = state_key(&[&self.settings.application, caller.id(), surface, thread]);
        let existing = store.load(constants::SURFACE_MAPPING_SCOPE, &key)?;
        if existing
            .as_ref()
            .is_some_and(|s| s.value != json!(conversation))
        {
            return Err(Error(
                "surface already linked to another conversation".into(),
            ));
        }
        if existing.is_none() {
            store.compare_exchange(
                constants::SURFACE_MAPPING_SCOPE,
                &key,
                None,
                json!(conversation),
            )?;
        }
        Ok(())
    }
    pub(crate) fn append_message(
        &self,
        caller: &VerifiedCaller,
        id: &str,
        message: ConversationMessage,
    ) -> Result<()> {
        let store = self
            .conversations
            .as_deref()
            .ok_or_else(|| Error("conversation storage not configured".into()))?;
        let key = state_key(&[&self.settings.application, caller.id(), id]);
        if self
            .conversation(caller, id)?
            .messages
            .iter()
            .any(|existing| existing.id == message.id)
        {
            return Ok(());
        }
        mutate(
            store,
            constants::CONVERSATION_SCOPE,
            &key,
            || unreachable!("conversation checked above"),
            |c: &mut Conversation| {
                if !c.messages.iter().any(|m| m.id == message.id) {
                    c.messages.push(message.clone());
                    c.history.push(ConversationHistory::Message {
                        message: message.clone(),
                    });
                }
                Ok(())
            },
        )?;
        Ok(())
    }
    fn append_tool_history(
        &self,
        caller: &VerifiedCaller,
        id: &str,
        agent: &str,
        context: &Invocation,
        exchange: agent360_core::ToolExchange,
    ) -> Result<()> {
        let store = self
            .conversations
            .as_deref()
            .ok_or_else(|| Error("conversation storage not configured".into()))?;
        let key = state_key(&[&self.settings.application, caller.id(), id]);
        let item_id = format!(
            "{}/{}/{}/{}/{}",
            context.run_id, agent, context.step_id, context.attempt, exchange.call_id
        );
        mutate(
            store,
            constants::CONVERSATION_SCOPE,
            &key,
            || unreachable!("conversation exists"),
            |c: &mut Conversation| {
                if !c
                    .history
                    .iter()
                    .any(|item| matches!(item,ConversationHistory::Tool{id,..} if id==&item_id))
                {
                    c.history.push(ConversationHistory::Tool {
                        id: item_id.clone(),
                        agent: agent.into(),
                        run_id: context.run_id.clone(),
                        step_id: context.step_id.clone(),
                        attempt: context.attempt,
                        exchange: exchange.clone(),
                    });
                }
                Ok(())
            },
        )?;
        Ok(())
    }
    pub fn dispatch(
        &self,
        event: IncomingEvent,
        caller: &VerifiedCaller,
        trusted_traceparent: Option<&str>,
    ) -> Result<DispatchResult> {
        self.dispatch_mode(event, caller, trusted_traceparent, false, None, false)
    }
    pub fn dispatch_with_progress(
        &self,
        event: IncomingEvent,
        caller: &VerifiedCaller,
        trusted_traceparent: Option<&str>,
        progress: std::sync::Arc<dyn agent360_core::ProgressSink>,
    ) -> Result<DispatchResult> {
        self.dispatch_mode(
            event,
            caller,
            trusted_traceparent,
            false,
            Some(progress),
            false,
        )
    }
    pub fn dispatch_stream(
        &self,
        event: IncomingEvent,
        caller: &VerifiedCaller,
        trace: Option<&str>,
        progress: Option<std::sync::Arc<dyn agent360_core::ProgressSink>>,
    ) -> Result<DispatchResult> {
        self.dispatch_mode(event, caller, trace, false, progress, true)
    }
    /// Durably accept a delivery without executing task code, suitable for fast transport ACK.
    pub fn enqueue_event(
        &self,
        event: IncomingEvent,
        caller: &VerifiedCaller,
        trusted_traceparent: Option<&str>,
    ) -> Result<DispatchResult> {
        self.dispatch_mode(event, caller, trusted_traceparent, true, None, false)
    }
    fn dispatch_mode(
        &self,
        event: IncomingEvent,
        caller: &VerifiedCaller,
        trusted_traceparent: Option<&str>,
        enqueue_only: bool,
        progress: Option<std::sync::Arc<dyn agent360_core::ProgressSink>>,
        content_stream: bool,
    ) -> Result<DispatchResult> {
        self.validate()?;
        if event.event_id.trim().is_empty() {
            return Err(Error("event ID must not be blank".into()));
        }
        let trigger = self
            .triggers
            .get(&event.trigger)
            .ok_or_else(|| Error("trigger not found".into()))?;
        let mut target = event.target.clone();
        let mut conversation = None;
        let authorize_target =
            |target: &Option<String>| self.authorize(caller, event.operation_for(target));
        if target.is_some() || !matches!(trigger, Trigger::UserMessage) {
            authorize_target(&target)?;
        }
        if matches!(trigger, Trigger::UserMessage) {
            let surface = event
                .surface
                .as_deref()
                .ok_or_else(|| Error("chat surface required".into()))?;
            if !self.surfaces.contains_key(surface) {
                return Err(Error("surface not registered".into()));
            }
            if let Some(target) = &target {
                self.check_binding(target, surface)?;
                let policy = self
                    .policy(target)
                    .ok_or_else(|| Error("agent has no chat policy".into()))?;
                if !policy.allows_surface(surface) {
                    return Err(Error("agent has not enabled this surface".into()));
                }
                if !self
                    .triggered_workflows
                    .contains_key(&(event.trigger.clone(), Some(target.clone())))
                {
                    return Err(Error(
                        "triggered workflow for trigger/agent not found".into(),
                    ));
                }
            }
            let store = self
                .conversations
                .as_deref()
                .ok_or_else(|| Error("conversation storage not configured".into()))?;
            let thread = event
                .thread
                .as_deref()
                .ok_or_else(|| Error("surface thread required".into()))?;
            let map_key = state_key(&[&self.settings.application, caller.id(), surface, thread]);
            let mapping = store.load(constants::SURFACE_MAPPING_SCOPE, &map_key)?;
            let id = if let Some(mapped) = mapping {
                mapped
                    .value
                    .as_str()
                    .ok_or_else(|| Error("invalid surface mapping".into()))?
                    .to_owned()
            } else {
                if event.conversation.is_some() {
                    return Err(Error(
                        "link external surface explicitly before selecting its conversation".into(),
                    ));
                }
                let id = telemetry::TraceContext::fresh().trace_id;
                let selected = target
                    .clone()
                    .ok_or_else(|| Error("new conversation requires an addressed agent".into()))?;
                let key = state_key(&[&self.settings.application, caller.id(), &id]);
                let c = Conversation {
                    id: id.clone(),
                    application: self.settings.application.clone(),
                    caller: caller.id.clone(),
                    default_target: selected,
                    user_id: Some(self.ensure_user(caller)?.user_id),
                    messages: vec![],
                    history: vec![],
                };
                store.compare_exchange(
                    constants::CONVERSATION_SCOPE,
                    &key,
                    None,
                    serde_json::to_value(c).map_err(|e| Error(e.to_string()))?,
                )?;
                self.link_surface(caller, &id, surface, thread)?;
                id
            };
            if event
                .conversation
                .as_ref()
                .is_some_and(|asked| asked != &id)
            {
                return Err(Error("surface conversation mismatch".into()));
            }
            let c = self.conversation(caller, &id)?;
            if target.is_none() {
                self.check_binding(&c.default_target, surface)?;
                target = Some(c.default_target);
                authorize_target(&target)?;
            }
            let policy = target
                .as_ref()
                .and_then(|key| self.policy(key))
                .ok_or_else(|| Error("agent has no chat policy".into()))?;
            if !policy.allows_surface(surface) {
                return Err(Error("agent has not enabled this surface".into()));
            }
            conversation = Some(id);
        } else if target.is_some() || event.surface.is_some() || event.conversation.is_some() {
            return Err(Error("non-chat event cannot select chat identity".into()));
        }
        let triggered_workflow = self
            .triggered_workflows
            .get(&(event.trigger.clone(), target.clone()))
            .ok_or_else(|| Error("triggered workflow for trigger/agent not found".into()))?;
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("execution state capability unavailable".into()))?;
        let delivery_key = state_key(&[
            &self.settings.application,
            caller.id(),
            &event.trigger,
            target.as_deref().unwrap_or(""),
            event.surface.as_deref().unwrap_or(""),
            event.thread.as_deref().unwrap_or(""),
            &event.event_id,
        ]);
        let mut initial = false;
        let saved = store.load(constants::EVENT_SCOPE, &delivery_key)?;
        let receipt: Receipt = if let Some(saved) = saved {
            serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?
        } else {
            let mut context = Invocation::default();
            let run_id = telemetry::TraceContext::fresh().trace_id;
            self.admit_release(&run_id, &mut context, false)?;
            self.pin(&mut context)?;
            let candidate = Receipt {
                service_pin: self.service_admission(triggered_workflow, caller, &event)?,
                release_pin: context.release_pin,
                shared_reply: match (&target, &event.surface, &event.thread) {
                    (Some(agent), Some(surface), Some(thread)) => Some(
                        self.shared_policy
                            .is_some_and(|p| p(agent, surface, thread, caller.id())),
                    ),
                    _ => None,
                },
                trace: Some(telemetry::TraceContext::fresh()),
                generation: context.config_generation,
                workflow: triggered_workflow.workflow.clone(),
                workflow_version: self
                    .workflow_at(
                        &triggered_workflow.workflow,
                        &self.settings.release,
                        conversation.is_some(),
                    )?
                    .version
                    .clone(),
                release: self.settings.release.clone(),
                run_id,
                conversation: conversation.clone(),
                input: (triggered_workflow.translate)(event.payload.clone())?,
                payload: event.payload.clone(),
            };
            match store.compare_exchange(
                constants::EVENT_SCOPE,
                &delivery_key,
                None,
                serde_json::to_value(&candidate).map_err(|e| Error(e.to_string()))?,
            ) {
                Ok(_) => {
                    initial = true;
                    candidate
                }
                Err(error) => {
                    let winner = store
                        .load(constants::EVENT_SCOPE, &delivery_key)?
                        .ok_or(error)?;
                    serde_json::from_value(winner.value).map_err(|e| Error(e.to_string()))?
                }
            }
        };
        let mut admitted = Invocation {
            release_pin: receipt.release_pin.clone(),
            config_generation: receipt.generation,
            ..Default::default()
        };
        self.admit_release(&receipt.run_id, &mut admitted, true)?;
        // Only the persisted receipt can select a prior release's trigger destination.
        let triggered_workflow = if target.is_none() {
            self.retired_hooks
                .get(&(receipt.release.clone(), event.trigger.clone()))
                .unwrap_or(triggered_workflow)
        } else {
            triggered_workflow
        };
        let graph = self.workflow_at(
            &triggered_workflow.workflow,
            &receipt.release,
            conversation.is_some(),
        )?;
        if receipt.payload != event.payload
            || receipt.conversation != conversation
            || receipt.workflow != triggered_workflow.workflow
            || receipt.workflow_version != graph.version
        {
            return Err(Error(
                "duplicate event changed payload or conversation".into(),
            ));
        }
        let trace_key = telemetry::propagation_key(&self.settings.application, &receipt.run_id);
        let root = if let Some(saved) = store.load(telemetry::TRACE_SCOPE, &trace_key)? {
            serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?
        } else {
            let root = receipt
                .trace
                .clone()
                .unwrap_or_else(telemetry::TraceContext::fresh);
            if let Err(error) =
                store.compare_exchange(telemetry::TRACE_SCOPE, &trace_key, None, json!(root))
            {
                let saved = store
                    .load(telemetry::TRACE_SCOPE, &trace_key)?
                    .ok_or(error)?;
                serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?
            } else {
                root
            }
        };
        use telemetry::vocabulary::trigger as kind;
        let kind = match trigger {
            Trigger::UserMessage => kind::USER_MESSAGE,
            Trigger::Webhook => kind::WEBHOOK,
            Trigger::Cron { .. } => kind::CRON,
        };
        let mut signal = telemetry::Operation::dispatch(
            root,
            receipt.run_id.clone(),
            kind,
            trusted_traceparent.and_then(telemetry::TraceContext::parse),
            !initial,
        );
        signal.identify(&receipt.run_id, &[kind, &event.trigger]);
        let _context = signal.enter_context();
        if let Some(p) = &receipt.service_pin {
            self.retain_service_pin(&receipt.run_id, p)?;
        }
        let execution_caller = VerifiedCaller::new(
            receipt
                .service_pin
                .as_ref()
                .map_or(caller.id(), |p| p.subject.as_str()),
        )?;
        let canonical_user = self.ensure_user(&execution_caller)?;

        let reply = crate::messaging::reply_kind(graph);
        let messaging = graph
            .nodes
            .values()
            .any(|n| crate::messaging::builtin(n).is_some());
        if messaging && conversation.is_some() && reply.is_none() {
            return Err(Error(
                "notifications cannot serve as implicit chat answers".into(),
            ));
        }
        let context = Invocation {
            explicit_reply: reply.is_some(),
            shared_reply: reply.is_some() && receipt.shared_reply.unwrap_or(false),
            reply_surface: reply.and(event.surface.clone()),
            reply_thread: reply.and(event.thread.clone()),
            content_stream: self.settings.resumable_streams && content_stream && reply.is_some(),
            config_generation: receipt.generation,
            release_pin: admitted.release_pin,
            triggered_workflow_id: Some(
                self.triggered_identity_at(triggered_workflow, &receipt.release)?,
            ),
            trigger_event_id: Some(event.event_id.clone()),
            progress,
            user_id: Some(canonical_user.user_id.clone()),
            trace: Some(signal.context()),
            application: self.settings.application.clone(),
            caller: execution_caller.id.clone(),
            request_locale: caller.locale.clone(),
            service_revision: receipt.service_pin.as_ref().map(|p| p.revision.clone()),
            conversation: conversation.clone(),
            addressed_agent: target.clone(),
            run_id: receipt.run_id.clone(),
            ..Invocation::default()
        };
        if reply.is_some() {
            self.verify_origin(&context, context.shared_reply)?;
        }
        if let (Some(id), Some(target)) = (&conversation, &target)
            && !self.policy(target).is_some_and(|p| {
                !p.execution.processors.is_empty()
                    && matches!(p.strategy, AgentStrategy::DefaultLoop)
            })
        {
            self.append_message(
                caller,
                id,
                ConversationMessage {
                    id: format!("{}/incoming", receipt.run_id),
                    target: target.clone(),
                    author: caller.id.clone(),
                    content: event.payload,
                    run_id: receipt.run_id.clone(),
                    parent_step: None,
                    author_user: Some(canonical_user.user_id.clone()),
                },
            )?;
        }
        let run = if enqueue_only {
            self.enqueue_workflow_at(
                &triggered_workflow.workflow,
                &receipt.run_id,
                receipt.input,
                context,
                &receipt.release,
            )?
        } else {
            self.run_workflow_at(
                &triggered_workflow.workflow,
                &receipt.run_id,
                receipt.input,
                context,
                &receipt.release,
            )?
        };
        let messages: Vec<ConversationMessage> = if let Some(id) = &conversation {
            let existing = self.conversation(caller, id)?;
            if run.status == RunStatus::Succeeded
                && !existing.messages.iter().any(|m| {
                    (m.run_id == run.id || m.run_id.starts_with(&format!("{}/", run.id)))
                        && m.author != caller.id
                })
                && let Some(target) = &target
            {
                self.append_message(
                    caller,
                    id,
                    ConversationMessage {
                        id: format!("{}/result", run.id),
                        target: target.clone(),
                        author: target.clone(),
                        content: self.presentation(&run)?,
                        run_id: run.id.clone(),
                        parent_step: None,
                        author_user: None,
                    },
                )?;
            }
            self.conversation(caller, id)?
                .messages
                .into_iter()
                .filter(|m| m.run_id == run.id || m.run_id.starts_with(&format!("{}/", run.id)))
                .collect()
        } else {
            vec![]
        };
        let mut activity = telemetry::Activity::default();
        for message in messages.iter().filter(|m| m.run_id == run.id) {
            if message.id == format!("{}/incoming", run.id) {
                activity.question_ref = Some(telemetry::message_ref(&message.id))
            }
            if message.id == format!("{}/result", run.id) {
                activity.reply_ref = Some(telemetry::message_ref(&message.id))
            }
        }
        if activity.question_ref.is_some() || activity.reply_ref.is_some() {
            signal.activity(&run.id, activity)
        }
        signal.outcome(if run.status == RunStatus::Queued {
            telemetry::QUEUED
        } else if run.status == RunStatus::Succeeded {
            telemetry::SUCCESS
        } else if run.status == RunStatus::Cancelled {
            telemetry::CANCELLED
        } else if matches!(
            run.status,
            RunStatus::WaitingForApproval | RunStatus::WaitingForInput | RunStatus::Paused
        ) {
            telemetry::PAUSED
        } else {
            telemetry::FAILURE
        });
        Ok(DispatchResult {
            run,
            conversation,
            messages,
        })
    }
    /// Authorized adapter polling for a known delivery, including while dispatch is running.
    pub fn delivery_run(
        &self,
        event: &IncomingEvent,
        caller: &VerifiedCaller,
    ) -> Result<Option<agent360_runtime::graph::GraphRun>> {
        Ok(self.stored_delivery(event, caller)?.map(|(_, run)| run))
    }

    /// Recover only an already admitted chat identity, without starting or resuming work.
    pub fn accepted_chat_run(
        &self,
        event: &IncomingEvent,
        caller: &VerifiedCaller,
    ) -> Result<Option<String>> {
        self.authorize(caller, event.dispatch_operation())?;
        let (Some(target), Some(surface), Some(thread)) =
            (&event.target, &event.surface, &event.thread)
        else {
            return Err(Error("addressed chat event required".into()));
        };
        if !self.has_chat_triggered_workflow(target, surface, &event.trigger) {
            return Err(Error("chat route unavailable".into()));
        }
        self.check_binding(target, surface)?;
        let Some((receipt, run)) = self.stored_delivery(event, caller)? else {
            return Ok(None);
        };
        let mapping = self
            .conversations
            .as_deref()
            .ok_or_else(|| Error("conversation storage not configured".into()))?
            .load(
                constants::SURFACE_MAPPING_SCOPE,
                &state_key(&[&self.settings.application, caller.id(), surface, thread]),
            )?;
        let current = mapping.as_ref().and_then(|m| m.value.as_str());
        if current.is_none()
            || current != receipt.conversation.as_deref()
            || event
                .conversation
                .as_ref()
                .is_some_and(|id| Some(id.as_str()) != current)
            || receipt.payload != event.payload
        {
            return Err(Error(
                "duplicate event changed payload or conversation".into(),
            ));
        }
        Ok(Some(run.id))
    }

    fn stored_delivery(
        &self,
        event: &IncomingEvent,
        caller: &VerifiedCaller,
    ) -> Result<Option<(Receipt, GraphRun)>> {
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("execution state capability unavailable".into()))?;
        let key = state_key(&[
            &self.settings.application,
            caller.id(),
            &event.trigger,
            event.target.as_deref().unwrap_or(""),
            event.surface.as_deref().unwrap_or(""),
            event.thread.as_deref().unwrap_or(""),
            &event.event_id,
        ]);
        let Some(receipt) = store.load(constants::EVENT_SCOPE, &key)? else {
            return Ok(None);
        };
        let receipt: Receipt =
            serde_json::from_value(receipt.value).map_err(|e| Error(e.to_string()))?;
        store
            .load(
                &format!("execution:{}", self.settings.application),
                &receipt.run_id,
            )?
            .map(|state| serde_json::from_value(state.value).map_err(|e| Error(e.to_string())))
            .transpose()
            .map(|run| run.map(|r| (receipt, r)))
    }
    pub fn trigger(&self, key: &str) -> Result<&Trigger> {
        self.triggers
            .get(key)
            .ok_or_else(|| Error("trigger not found".into()))
    }
    pub fn surface(&self, key: &str) -> Result<&ChatSurface> {
        self.surfaces
            .get(key)
            .ok_or_else(|| Error("surface not found".into()))
    }
    pub fn tick(&self, unix_seconds: i64) -> Result<Vec<DispatchResult>> {
        agent360_core::telemetry::observe(agent360_core::telemetry::SCHEDULER, || {
            let at = chrono::DateTime::from_timestamp(unix_seconds, 0)
                .ok_or_else(|| Error("invalid scheduler time".into()))?;
            let caller = VerifiedCaller::new("scheduler")?;
            let mut results = vec![];
            let store = self
                .runtime
                .store()
                .state_store()
                .ok_or_else(|| Error("scheduler state capability unavailable".into()))?;
            for (key, trigger) in &self.triggers {
                if let Trigger::Cron { expression } = trigger {
                    let cursor_key = state_key(&[&self.settings.application, key]);
                    let saved = store.load(constants::SCHEDULE_SCOPE, &cursor_key)?;
                    let previous = saved
                        .as_ref()
                        .and_then(|s| s.value.as_i64())
                        .unwrap_or(unix_seconds.saturating_sub(1));
                    if previous > unix_seconds {
                        return Err(Error("scheduler clock moved behind stored cursor".into()));
                    }
                    if previous == unix_seconds {
                        continue;
                    }
                    let from = chrono::DateTime::from_timestamp(previous, 0)
                        .ok_or_else(|| Error("invalid scheduler cursor".into()))?;
                    let schedule =
                        cron::Schedule::from_str(expression).map_err(|e| Error(e.to_string()))?;
                    let due: Vec<_> = schedule
                        .after(&from)
                        .take_while(|t| *t <= at)
                        .take(constants::MAX_CRON_CATCHUP)
                        .collect();
                    let next_cursor = if due.len() == constants::MAX_CRON_CATCHUP {
                        due.last()
                            .map(|time| time.timestamp())
                            .unwrap_or(unix_seconds)
                    } else {
                        unix_seconds
                    };
                    for scheduled in due {
                        results.push(self.dispatch(
                            IncomingEvent {
                                trigger: key.clone(),
                                event_id: scheduled.timestamp().to_string(),
                                target: None,
                                surface: None,
                                thread: None,
                                conversation: None,
                                payload: json!({"scheduled_at":scheduled.timestamp()}),
                            },
                            &caller,
                            None,
                        )?);
                    }
                    store.compare_exchange(
                        constants::SCHEDULE_SCOPE,
                        &cursor_key,
                        saved.as_ref().map(|s| s.revision),
                        json!(next_cursor),
                    )?;
                }
            }
            Ok(results)
        })
    }
    pub fn remember(
        &self,
        caller: &VerifiedCaller,
        agent: &str,
        id: &str,
        content: &str,
        created_seconds: u64,
    ) -> Result<()> {
        let policy = self
            .policy(agent)
            .and_then(|p| p.long_term.as_ref())
            .ok_or_else(|| Error("long-term memory is not enabled for agent".into()))?;
        let store = self
            .memory
            .as_deref()
            .ok_or_else(|| Error("memory storage not configured".into()))?;
        let key = state_key(&[&self.settings.application, caller.id(), agent]);
        mutate(
            store,
            constants::MEMORY_SCOPE,
            &key,
            Vec::new,
            |entries: &mut Vec<MemoryEntry>| {
                entries.retain(|e| {
                    created_seconds.saturating_sub(e.created_seconds) <= policy.retention_seconds
                        && e.id != id
                });
                entries.push(MemoryEntry {
                    id: id.into(),
                    created_seconds,
                    content: content.into(),
                });
                if entries.len() > policy.max_entries {
                    entries.drain(..entries.len() - policy.max_entries);
                }
                Ok(())
            },
        )?;
        Ok(())
    }
    pub fn recall(
        &self,
        caller: &VerifiedCaller,
        agent: &str,
        at_seconds: u64,
    ) -> Result<Vec<MemoryEntry>> {
        let policy = self
            .policy(agent)
            .and_then(|p| p.long_term.as_ref())
            .ok_or_else(|| Error("long-term memory is not enabled for agent".into()))?;
        let store = self
            .memory
            .as_deref()
            .ok_or_else(|| Error("memory storage not configured".into()))?;
        let key = state_key(&[&self.settings.application, caller.id(), agent]);
        let mut entries: Vec<MemoryEntry> = store
            .load(constants::MEMORY_SCOPE, &key)?
            .map(|s| serde_json::from_value(s.value).map_err(|e| Error(e.to_string())))
            .transpose()?
            .unwrap_or_default();
        entries
            .retain(|e| at_seconds.saturating_sub(e.created_seconds) <= policy.retention_seconds);
        entries.reverse();
        entries.truncate(policy.retrieve_limit);
        Ok(entries)
    }
    pub(crate) fn selected_context(
        &self,
        key: &str,
        input: &str,
        context: &Invocation,
    ) -> Result<String> {
        let policy = self.policy(key).cloned().unwrap_or_default();
        if context.shared_reply {
            return Ok(input.to_owned());
        }
        let mut selected = input.to_owned();
        if !context.caller.is_empty() {
            let caller = VerifiedCaller::new(context.caller.clone())?;
            let mut history = vec![];
            if let Some(id) = &context.conversation
                && policy.short_term_messages > 0
            {
                let c = self.conversation(&caller, id)?;
                let items = if c.history.is_empty() {
                    c.messages
                        .into_iter()
                        .map(|message| ConversationHistory::Message { message })
                        .collect()
                } else {
                    c.history
                };
                history = recent_history(items, key, policy.short_term_messages);
                if policy.thread_scoped_history && context.explicit_reply {
                    // History is newest first. A linked surface, an unfinished turn or an
                    // unavailable record is a boundary, never a reason to use older facts.
                    let mut verified = BTreeSet::new();
                    let keep = history
                        .iter()
                        .take_while(|item| {
                            let run_id = match item {
                                ConversationHistory::Message { message } => &message.run_id,
                                ConversationHistory::Tool { run_id, .. } => run_id,
                            };
                            if run_id == &context.run_id || verified.contains(run_id) {
                                return true;
                            }
                            let Ok(previous) = self.graph_run(run_id) else {
                                return false;
                            };
                            let origin = &previous.context;
                            previous.status == RunStatus::Succeeded
                                && origin.explicit_reply
                                && !origin.shared_reply
                                && origin.caller == context.caller
                                && origin.user_id == context.user_id
                                && origin.conversation == context.conversation
                                && origin.addressed_agent == context.addressed_agent
                                && origin.reply_surface == context.reply_surface
                                && origin.reply_thread == context.reply_thread
                                && verified.insert(run_id.clone())
                        })
                        .count();
                    history.truncate(keep);
                }
                history.reverse();
                // Avoid including controls, tokens or a duplicate UI tree in the agent prompt.
                for item in &mut history {
                    if let ConversationHistory::Message { message } = item
                        && message.author == key
                        && message.content["a2ui"].is_array()
                        && message.content["text"].is_string()
                    {
                        message.content = message.content["text"].clone();
                    }
                }
            }
            let memory = if policy.long_term.is_some() {
                self.recall(&caller, key, now())?
            } else {
                vec![]
            };
            if !history.is_empty() || !memory.is_empty() {
                selected = json!({"current":input,"history":history,"memory":memory}).to_string();
            }
        }
        Ok(selected)
    }
    pub(crate) fn run_agent_graph(
        &self,
        key: &str,
        workflow: &str,
        selected: String,
        context: &Invocation,
    ) -> Result<GraphRun> {
        if context.delegation.iter().any(|agent| agent == key)
            || context.delegation.len() >= constants::MAX_DELEGATION_DEPTH
        {
            return Err(Error("delegation cycle/depth limit".into()));
        }
        let mut child = context.clone();
        child.delegation.push(key.into());
        child.parent_step = Some(context.step_id.clone());
        child.parent_run = Some(context.run_id.clone());
        let id = format!("{}/agent:{key}:{}", context.run_id, context.step_id);
        if context.durable {
            self.run_workflow(workflow, &id, json!(selected), child)
        } else {
            self.execute_workflow(workflow, json!(selected), child)
        }
    }
    pub(crate) fn invoke_with_context(
        &self,
        key: &str,
        input: &str,
        context: &Invocation,
    ) -> Result<String> {
        let mut execution = context
            .trace
            .as_ref()
            .map(|p| telemetry::Operation::continue_from(telemetry::AGENT, p))
            .unwrap_or_else(|| telemetry::Operation::start(telemetry::AGENT));
        let _context = execution.enter_context();
        let mut traced = context.clone();
        traced.loop_agent = Some(key.to_owned());
        self.prepare_control("", &mut traced)?;
        traced.check_control()?;
        self.effective_agent(key, &mut traced)?;
        if let Some(schema) = &traced.requested_result {
            crate::agent_schema::compile("requested output", schema)?;
            if traced
                .model_override
                .as_ref()
                .is_some_and(|m| !m.output_schema.is_null() && m.output_schema != *schema)
            {
                return Err(Error("agent output contract conflict".into()));
            }
        }
        if let Some(settings) = &traced.model_override {
            crate::agent_schema::validate("input", &settings.input_schema, input)?;
        }
        traced.trace = Some(execution.context());
        let context = &traced;
        let component = self
            .components
            .get(key)
            .ok_or_else(|| Error(format!("component not found: {key}")))?;
        if context.delegation.iter().any(|agent| agent == key)
            || context.delegation.len() >= constants::MAX_DELEGATION_DEPTH
        {
            return Err(Error("delegation cycle/depth limit".into()));
        }
        let policy = self.policy(key).cloned().unwrap_or_default();
        let selected = self.selected_context(key, input, context)?;
        traced.selected_context_envelope = selected != input;
        traced.accepted_input = (!policy.execution.processors.is_empty()
            && traced.addressed_agent.as_deref() == Some(key)
            && traced.trigger_event_id.is_some()
            && traced.conversation.is_some()
            && traced.delegation.is_empty())
        .then(Default::default);
        let context = &traced;
        let result = match &policy.strategy {
            AgentStrategy::DefaultLoop => {
                let report = component
                    .executor
                    .execute_in(&selected, context, Some(self));
                // Ordinary tool failures retain their attempt history. Guarded turns
                // publish neither input nor history until their output is accepted.
                if let Ok(accepted) = &report.result {
                    context.check_control()?;
                    if let Some(settings) = &context.model_override {
                        crate::agent_schema::validate("output", &settings.output_schema, accepted)?;
                    }
                    if let Some(schema) = &context.requested_result {
                        crate::agent_schema::validate("requested output", schema, accepted)?;
                    }
                    if let Some(id) = &context.conversation
                        && let Some(current) =
                            context.accepted_input.as_ref().and_then(|slot| slot.get())
                    {
                        self.append_message(
                            &VerifiedCaller::new(context.caller.clone())?,
                            id,
                            ConversationMessage {
                                id: format!("{}/incoming", context.run_id),
                                target: key.into(),
                                author: context.caller.clone(),
                                content: json!(current),
                                run_id: context.run_id.clone(),
                                parent_step: None,
                                author_user: context.user_id.clone(),
                            },
                        )?;
                    }
                }
                if let Some(id) = &context.conversation
                    && policy.tool_history.enabled
                    && (report.result.is_ok() || policy.execution.processors.is_empty())
                {
                    let caller = VerifiedCaller::new(context.caller.clone())?;
                    for mut exchange in report.tools {
                        if !policy.tool_history.keep_arguments {
                            exchange.arguments = Value::Null;
                        }
                        if !policy.tool_history.keep_results {
                            exchange.result = None;
                            exchange.error = None;
                        }
                        if let Some(redact) = &policy.tool_history.redactor {
                            redact(&mut exchange);
                        }
                        self.append_tool_history(&caller, id, key, context, exchange)?;
                    }
                }
                report.result?
            }
            AgentStrategy::Router { provider, model } => {
                let mut budget = policy.execution.limits.intersect(context.network_limits);
                let calls = component
                    .agent
                    .as_ref()
                    .map_or(0, |agent| agent.max_model_calls)
                    .min(budget.max_model_calls.unwrap_or(usize::MAX));
                if calls < 2 || budget.max_calls.is_some_and(|n| n < 2) {
                    return Err(Error(
                        "network requires a routing and specialist call".into(),
                    ));
                }
                budget.max_model_calls = Some(calls - 1);
                budget.max_calls = budget.max_calls.map(|n| n - 1);
                #[derive(Serialize, Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Choice {
                    target: String,
                    context: String,
                }
                let key_for_choice = state_key(&[
                    &self.settings.application,
                    &context.run_id,
                    &context.step_id,
                    key,
                ]);
                let store = self.runtime.store().state_store();
                let saved = if !context.run_id.is_empty() {
                    store
                        .map(|s| s.load(constants::ROUTER_SCOPE, &key_for_choice))
                        .transpose()?
                        .flatten()
                } else {
                    None
                };
                let choice: Choice = if let Some(saved) = saved {
                    serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?
                } else {
                    let mut model_signal = execution.child(telemetry::MODEL);
                    let _model_scope = model_signal.enter_context();
                    let response=self.providers.get(provider).ok_or_else(||Error("router provider missing".into()))?.complete_checked(&ModelRequest{control:context.control.clone(),
                        model:model.clone(),messages:vec![Message::text(Role::System,format!("{}\nSelect one allowed agent and selected context as JSON: {:?}", component.agent.as_ref().map(|agent| agent.instructions.as_str()).unwrap_or(""), policy.allowed_subagents)),Message::text(Role::User,selected)],tools:vec![],options: Default::default(), extensions:Value::Null})?;
                    let text = response
                        .final_text()
                        .map_err(|_| Error("router requires successful final text".into()))?;
                    let choice: Choice =
                        serde_json::from_str(&text).map_err(|e| Error(e.to_string()))?;
                    if !policy.allowed_subagents.contains(&choice.target) {
                        return Err(Error("router selected a disallowed target".into()));
                    }
                    if !context.run_id.is_empty() {
                        let store = store.ok_or_else(|| {
                            Error("router decision state capability unavailable".into())
                        })?;
                        store.compare_exchange(
                            constants::ROUTER_SCOPE,
                            &key_for_choice,
                            None,
                            serde_json::to_value(&choice).map_err(|e| Error(e.to_string()))?,
                        )?;
                    }
                    model_signal.success();
                    choice
                };
                let mut routed = context.clone();
                routed.network_limits = budget;
                routed.history.clear();
                routed.model_override = None;
                routed.selected_context_envelope = false;
                agent360_core::StepHost::check_run_control(self, &routed)?;
                self.delegate(key, &choice.target, &choice.context, &routed)?
            }
            AgentStrategy::Workflow { key: workflow } => {
                let run = self.run_agent_graph(key, workflow, selected, context)?;
                run.output
                    .map(|v| {
                        v.as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| v.to_string())
                    })
                    .ok_or_else(|| Error(format!("agent graph is paused or failed: {}", run.id)))?
            }
        };
        if let Some(settings) = &context.model_override {
            crate::agent_schema::validate("output", &settings.output_schema, &result)?;
        }
        if let Some(schema) = &context.requested_result {
            crate::agent_schema::validate("requested output", schema, &result)?;
        }
        if let Some(id) = &context.conversation {
            let caller = VerifiedCaller::new(context.caller.clone())?;
            if !context.explicit_reply && matches!(policy.strategy, AgentStrategy::DefaultLoop) {
                self.append_message(
                    &caller,
                    id,
                    ConversationMessage {
                        id: format!("{}/{key}/{}/reply", context.run_id, context.step_id),
                        target: context
                            .addressed_agent
                            .clone()
                            .unwrap_or_else(|| key.into()),
                        author: key.into(),
                        content: json!(result),
                        run_id: context.run_id.clone(),
                        parent_step: context.parent_step.clone(),
                        author_user: None,
                    },
                )?;
            }
            if !context.shared_reply
                && policy
                    .long_term
                    .as_ref()
                    .is_some_and(|p| p.write_after_reply)
            {
                self.remember(
                    &caller,
                    key,
                    &format!("{}/{}", context.run_id, context.step_id),
                    &result,
                    now(),
                )?;
            }
        }
        execution.success();
        Ok(result)
    }
    pub(crate) fn delegate(
        &self,
        parent: &str,
        target: &str,
        selected_context: &str,
        context: &Invocation,
    ) -> Result<String> {
        if !self
            .policy(parent)
            .is_some_and(|p| p.allowed_subagents.contains(target))
        {
            return Err(Error("delegation target is not allowed".into()));
        }
        let mut child = context.clone();
        child.delegation.push(parent.into());
        child.parent_step = Some(context.step_id.clone());
        child.parent_run = Some(context.run_id.clone());
        self.invoke_with_context(target, selected_context, &child)
    }
}

impl Default for LongTermMemory {
    fn default() -> Self {
        Self {
            retention_seconds: 30 * 86400,
            max_entries: 1000,
            retrieve_limit: 10,
            write_after_reply: false,
        }
    }
}

impl LongTermMemory {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn retention_days(mut self, days: u64) -> Self {
        self.retention_seconds = days.saturating_mul(86400);
        self
    }
    pub fn max_entries(mut self, count: usize) -> Self {
        self.max_entries = count;
        self
    }
    pub fn retrieve_limit(mut self, count: usize) -> Self {
        self.retrieve_limit = count;
        self
    }
    pub fn write_after_reply(mut self, enabled: bool) -> Self {
        self.write_after_reply = enabled;
        self
    }
}
