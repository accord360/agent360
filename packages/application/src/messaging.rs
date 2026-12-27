//! SDK-owned messaging nodes. The host supplies routing and authorization.
use crate::{
    Application, ChatSurface, Contract, Effect, Error, Graph, GraphTask, Input, Invocation, Node,
    Result, Transition, VerifiedCaller,
};
use agent360_core::{
    ComponentCall, DeliveryInput, DeliveryOutcome, FanOutOptions, FanOutReport,
    NotificationConversation, RunStore, StepHost, TaskOutcome, telemetry::TraceContext,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
pub mod content;
mod convert;
pub use content::{Card, Content, MessageContent};
pub use convert::{ReactWeb, Slack, SurfaceConverter, Validated, preview};
fn denied() -> Error {
    Error("message destination or capability unavailable".into())
}
fn check(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err(denied()) }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Auto,
    FinalOnly,
    StreamRequired,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Destination {
    pub recipient: String,
    pub conversation: NotificationConversation,
}
impl Destination {
    pub fn new_conversation(recipient: impl Into<String>) -> Self {
        Self {
            recipient: recipient.into(),
            conversation: NotificationConversation::New,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notice {
    pub destination: Destination,
    pub content: Content,
}
impl Notice {
    pub fn new(destination: Destination, content: Content) -> Self {
        Self {
            destination,
            content,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reply {
    pub requested: Mode,
    pub effective: String,
    pub reason: Option<String>,
    pub content: MessageContent,
    pub surface: String,
    pub shared: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NotificationResult {
    pub content: MessageContent,
    pub outcome: DeliveryOutcome,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecipientResult {
    pub content: MessageContent,
    #[serde(flatten)]
    pub delivery: agent360_core::ChildOutcome,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NotificationReport {
    pub children: Vec<RecipientResult>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Reply,
    Notify,
    NotifyGroup,
}
impl Kind {
    pub const ALL: [Self; 3] = [Self::Reply, Self::Notify, Self::NotifyGroup];
    pub fn id(self) -> &'static str {
        match self {
            Self::Reply => "sdk.reply",
            Self::Notify => "sdk.notify",
            Self::NotifyGroup => "sdk.notify-group",
        }
    }
    pub fn reply(self) -> bool {
        matches!(self, Self::Reply)
    }
    fn definition(self, available: bool) -> Value {
        let (name, audience, input, output) = match self {
            Self::Reply => (
                "Reply",
                "Originating DM or authorized shared thread",
                "Content",
                "Reply",
            ),
            Self::Notify => (
                "Notify",
                "One new private conversation",
                "Notice",
                "NotificationResult",
            ),
            Self::NotifyGroup => (
                "Notify Group",
                "New private conversation per recipient",
                "Notice[]",
                "NotificationReport",
            ),
        };
        json!({"id":self.id(),"name":name,"version":"1","origin":"sdk","effect":"idempotent","recovery":"receipt or explicit reconciliation","audience":audience,"input":input,"output":output,"formats":["text","A2UI 1.0"],"modes":if self.reply(){vec!["auto","final_only","stream_required"]}else{vec!["final_only"]},"available":available,"reason":if available{None}else if self.reply(){Some("Requires a verified conversation")}else{Some("Requires a bound notification route")}})
    }
}
/// Trusted incremental source. Each callback supplies a text delta or one complete A2UI message.
pub type Producer = fn(&str, &mut dyn FnMut(Content) -> Result<()>) -> Result<()>;
/// Bind a keyed webhook directly to SDK Notify Group. Prior destinations are
/// only used for replaying durable receipts from their exact releases.
#[derive(Clone)]
pub struct NotificationWebhook {
    pub trigger: String,
    pub sink: String,
    pub limit: usize,
    pub previous: Vec<(String, String)>,
}
pub struct MessagingTask {
    pub kind: Kind,
    pub mode: Mode,
    pub sink: String,
    pub max: usize,
    pub producer: Option<Producer>,
    /// Compatibility bindings for pre-existing DeliveryInput and keyed FanOutInput workflows.
    pub delivery_input: bool,
    pub keyed_child: Option<String>,
}
fn child(sink: &str) -> String {
    format!("sdk.delivery.{sink}")
}
impl MessagingTask {
    pub fn node(self, id: String) -> Node {
        let output = match self.kind {
            Kind::Notify => Contract::typed::<NotificationResult>(),
            Kind::NotifyGroup => Contract::typed::<NotificationReport>(),
            _ => Contract::typed::<Reply>(),
        };
        Node {
            id,
            version: "1".into(),
            task: Arc::new(self),
            input: Input::Root,
            output,
            next: Transition::End,
            effect: Effect::Idempotent,
            reviewer: None,
        }
    }
    fn child_workflow(&self) -> String {
        self.keyed_child
            .clone()
            .unwrap_or_else(|| child(&self.sink))
    }
    fn notify(&self, host: &dyn StepHost, ctx: &Invocation, input: Value) -> Result<TaskOutcome> {
        let group = self.kind == Kind::NotifyGroup;
        let keyed = self.keyed_child.is_some() || (group && self.delivery_input);
        let entries: Vec<(String, Notice)> = if keyed || self.delivery_input {
            let deliveries = if keyed {
                serde_json::from_value::<agent360_core::FanOutInput>(input)
                    .map_err(|_| denied())?
                    .items
                    .into_iter()
                    .map(|item| (item.key, item.input))
                    .collect()
            } else {
                vec![("recipient-0".to_owned(), input)]
            };
            deliveries
                .into_iter()
                .map(|(key, value)| {
                    let delivery: DeliveryInput =
                        serde_json::from_value(value).map_err(|_| denied())?;
                    #[derive(Deserialize)]
                    #[serde(deny_unknown_fields)]
                    struct Addressed {
                        conversation: NotificationConversation,
                        text: Option<String>,
                        ui: Option<Card>,
                    }
                    let fields: Addressed =
                        serde_json::from_value(delivery.content).map_err(|_| denied())?;
                    let content = match (fields.text, fields.ui) {
                        (Some(text), None) => Content::Text(text),
                        (None, Some(card)) => Content::Ui(card),
                        _ => return Err(denied()),
                    };
                    Ok((
                        key,
                        Notice::new(
                            Destination {
                                recipient: delivery.recipient,
                                conversation: fields.conversation,
                            },
                            content,
                        ),
                    ))
                })
                .collect::<Result<_>>()?
        } else {
            let notices: Vec<Notice> =
                serde_json::from_value(if group { input } else { json!([input]) })
                    .map_err(|_| denied())?;
            notices
                .into_iter()
                .enumerate()
                .map(|(i, n)| (format!("recipient-{i}"), n))
                .collect()
        };
        check(entries.len() >= if group { 2 } else { 1 } && entries.len() <= self.max)?;
        let mut unique = BTreeSet::new();
        let mut items = vec![];
        let mut messages = BTreeMap::new();
        for (key, n) in entries {
            check(matches!(
                n.destination.conversation,
                NotificationConversation::New
            ))?;
            let recipient = n.destination.recipient;
            check(!recipient.trim().is_empty() && unique.insert(recipient.clone()))?;
            let card = n.content.canonical()?;
            let content = json!({"conversation":n.destination.conversation,"ui":card});
            check(
                messages
                    .insert(key.clone(), MessageContent::from(card))
                    .is_none(),
            )?;
            items.push(json!({"key":key,"input":{"recipient":recipient,"content":content}}));
        }
        let sink = self.sink.clone();
        let prepared = host.call(
            &ComponentCall::NotificationBatch { sink: sink.clone() },
            json!({"items":items}),
            ctx,
        )?;
        let TaskOutcome::Completed(batch) = prepared else {
            return Ok(prepared);
        };
        let result = if group {
            host.call(
                &ComponentCall::FanOut {
                    workflow: self.child_workflow(),
                    options: FanOutOptions {
                        max_children: self.max,
                        concurrency: 2,
                    },
                },
                batch,
                ctx,
            )?
        } else {
            host.call(
                &ComponentCall::Delivery { sink },
                batch["items"][0]["input"].clone(),
                ctx,
            )?
        };
        let pair = |output: Value| -> Result<Value> {
            if group {
                let report: FanOutReport = serde_json::from_value(output).map_err(|_| denied())?;
                check(report.children.len() == messages.len())?;
                let children = report
                    .children
                    .into_iter()
                    .map(|delivery| {
                        let content = messages.get(&delivery.key).ok_or_else(denied)?.clone();
                        Ok(RecipientResult { content, delivery })
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(json!(NotificationReport { children }))
            } else {
                let outcome = serde_json::from_value(output).map_err(|_| denied())?;
                Ok(json!(NotificationResult {
                    content: messages["recipient-0"].clone(),
                    outcome
                }))
            }
        };
        match result {
            TaskOutcome::Completed(output) => Ok(TaskOutcome::Completed(pair(output)?)),
            TaskOutcome::Failed { error, output } => Ok(TaskOutcome::Failed {
                error,
                output: pair(output)?,
            }),
            pending => Ok(pending),
        }
    }
}
impl GraphTask for MessagingTask {
    fn definition_id(&self) -> Option<&str> {
        Some(self.kind.id())
    }
    fn references(&self) -> Vec<ComponentCall> {
        if self.kind.reply() {
            return vec![];
        }
        let mut refs = vec![ComponentCall::NotificationBatch {
            sink: self.sink.clone(),
        }];
        if self.kind == Kind::NotifyGroup {
            refs.push(ComponentCall::FanOut {
                workflow: self.child_workflow(),
                options: FanOutOptions {
                    max_children: self.max,
                    concurrency: 2,
                },
            })
        }
        refs
    }
    fn execute(&self, input: Value, host: &dyn StepHost, ctx: &Invocation) -> Result<TaskOutcome> {
        ctx.check_control()?;
        if !self.kind.reply() {
            return self.notify(host, ctx, input);
        }
        let shared = ctx.shared_reply;
        let capable = host.reply_capability(ctx, shared)?;
        let stream = capable && self.producer.is_some() && self.mode != Mode::FinalOnly;
        check(self.mode != Mode::StreamRequired || stream)?;
        let card = if let Some(produce) = self.producer {
            let mut region = content::Region::default();
            let mut text = String::new();
            let mut result = Card {
                a2ui: vec![],
                fallback: String::new(),
                allow_text: false,
            };
            let mut failed = false;
            produce(input.as_str().ok_or_else(denied)?, &mut |chunk| {
                check(!failed)?;
                failed = true;
                ctx.check_control()?;
                let count = result.a2ui.len();
                let frame = match chunk {
                    Content::Text(delta) => {
                        check(
                            (count == 0 || !text.is_empty())
                                && !delta.is_empty()
                                && text.len() + delta.len() <= 3000,
                        )?;
                        text.push_str(&delta);
                        result.fallback = text.clone();
                        content::text_frame(&text, count == 0)
                    }
                    Content::Ui(mut card) => {
                        check(text.is_empty() && card.a2ui.len() == 1)?;
                        result.fallback = card.fallback;
                        result.allow_text = card.allow_text;
                        card.a2ui.remove(0)
                    }
                };
                check(content::safe(&result.fallback))?;
                region.apply(count + 1, frame.clone())?;
                if stream {
                    host.reply_frame(
                        ctx,
                        shared,
                        json!(MessageContent {
                            a2ui: vec![frame.clone()],
                            text: result.fallback.clone()
                        }),
                    )?;
                }
                result.a2ui.push(frame);
                failed = false;
                Ok(())
            })?;
            check(!failed)?;
            result.render()?;
            result
        } else {
            serde_json::from_value::<Content>(input)
                .map_err(|_| denied())?
                .canonical()?
        };
        let presentation = host.finish_reply(ctx, shared, json!(card))?;
        let reason = if presentation["degraded"] == true {
            Some("unsupported layout, accessible text only".into())
        } else if self.mode == Mode::Auto && !stream {
            Some(
                if self.producer.is_none() {
                    "final input"
                } else {
                    "final-only route"
                }
                .to_owned(),
            )
        } else {
            None
        };
        let content = MessageContent::from(card);
        Ok(TaskOutcome::Completed(json!(Reply {
            requested: self.mode,
            effective: if stream { "stream" } else { "final" }.into(),
            reason,
            content,
            surface: ctx.reply_surface.clone().ok_or_else(denied)?,
            shared
        })))
    }
}
pub fn builtin(node: &Node) -> Option<&MessagingTask> {
    (node.task.as_ref() as &dyn std::any::Any).downcast_ref()
}
pub(crate) fn reply_kind(graph: &Graph) -> Option<Kind> {
    graph
        .nodes
        .values()
        .filter_map(builtin)
        .find(|t| t.kind.reply())
        .map(|t| t.kind)
}
pub(crate) fn validate(graph: &Graph) -> Result<()> {
    let mut replies = 0;
    for node in graph.nodes.values() {
        if let Some(task) = builtin(node) {
            check(node.effect == Effect::Idempotent && node.version == "1")?;
            if task.kind.reply() {
                replies += 1;
                check(matches!(node.next, Transition::End))?;
            }
            if task.kind == Kind::NotifyGroup {
                check((2..=16).contains(&task.max))?;
            }
        } else if crate::control(node).is_none()
            && node
                .task
                .definition_id()
                .is_some_and(|k| k.starts_with("sdk."))
        {
            return Err(Error("reserved SDK step identity".into()));
        }
    }
    if replies > 0 {
        check(
            replies == 1
                && graph.nodes.values().all(|n| {
                    builtin(n).is_some_and(|t| t.kind.reply())
                        || matches!(n.next, Transition::Next(_) | Transition::Route { .. })
                }),
        )?;
    }
    Ok(())
}
pub type SharedPolicy = fn(&str, &str, &str, &str) -> bool;
pub type ActionHandler = fn(&VerifiedCaller, &str) -> Result<()>;
impl<S: RunStore> Application<'_, S> {
    pub fn messaging_definitions(&self) -> Vec<Value> {
        Kind::ALL
            .into_iter()
            .map(|k| {
                k.definition(if k.reply() {
                    !self.surfaces.is_empty()
                } else {
                    self.notification_routes
                        .values()
                        .any(|r| r.installation.is_some())
                })
            })
            .collect()
    }
    pub fn set_shared_reply_policy(&mut self, policy: SharedPolicy) {
        self.shared_policy = Some(policy);
    }
    pub fn register_message_action(&mut self, name: &str, handler: ActionHandler) -> Result<()> {
        check(!self.message_actions.contains_key(name) && !name.is_empty())?;
        self.message_actions.insert(name.into(), handler);
        Ok(())
    }
    pub(crate) fn bind_notification_webhook(&mut self, hook: NotificationWebhook) -> Result<()> {
        let NotificationWebhook {
            trigger,
            sink,
            limit,
            previous,
        } = hook;
        check(self.notification_routes.contains_key(&sink) && (2..=16).contains(&limit))?;
        let id = format!("sdk.notify-group.{trigger}");
        let delivery = child(&sink);
        check(!self.workflows.contains_key(&id))?;
        // A regular Notify Group placement may already have installed the
        // SDK child for this sink. Never substitute a project-defined graph.
        let shared_child = self
            .workflows
            .values()
            .flat_map(|g| g.nodes.values().filter_map(builtin))
            .any(|task| {
                task.kind == Kind::NotifyGroup && task.keyed_child.is_none() && task.sink == sink
            });
        check(shared_child || !self.workflows.contains_key(&delivery))?;
        self.register_trigger(trigger.clone(), crate::Trigger::Webhook)?;
        let binding = |workflow| crate::TriggeredWorkflow {
            trigger: trigger.clone(),
            target: None,
            workflow,
            translate: Ok,
        };
        for (release, flow) in &previous {
            if flow == &id {
                continue;
            }
            check(self.recovery.contains_key(&(release.clone(), flow.clone())))?;
            check(
                self.retired_hooks
                    .insert((release.clone(), trigger.clone()), binding(flow.clone()))
                    .is_none(),
            )?;
        }
        self.register_triggered_workflow(binding(id.clone()))?;
        let task = MessagingTask {
            kind: Kind::NotifyGroup,
            sink: sink.clone(),
            max: limit,
            producer: None,
            mode: Mode::FinalOnly,
            delivery_input: true,
            keyed_child: None,
        };
        let node = task.node("notify-group".into());
        self.sdk_plans.insert(
            id.clone(),
            Graph {
                id: id.clone(),
                version: "1".into(),
                start: node.id.clone(),
                max_steps: 1,
                input: Contract::typed::<agent360_core::FanOutInput>(),
                output: node.output.clone(),
                nodes: BTreeMap::from([(node.id.clone(), node)]),
            },
        );
        for (release, flow) in previous {
            if flow != id {
                continue;
            }
            let graph = self.sdk_plans[&id].clone();
            check(
                self.retired_hooks
                    .insert((release.clone(), trigger.clone()), binding(flow.clone()))
                    .is_none(),
            )?;
            check(
                self.recovery
                    .insert((release.clone(), flow), graph)
                    .is_none(),
            )?;
            self.recovery
                .entry((release, delivery.clone()))
                .or_insert_with(|| delivery_graph(sink.clone()));
        }
        if !shared_child {
            self.sdk_plans
                .entry(delivery)
                .or_insert_with(|| delivery_graph(sink));
        }
        Ok(())
    }
    pub(crate) fn install_delivery_children(&mut self) -> Result<()> {
        let sinks: BTreeSet<_> = self
            .workflows
            .values()
            .flat_map(|g| g.nodes.values().filter_map(builtin))
            .filter(|t| t.kind == Kind::NotifyGroup && t.keyed_child.is_none())
            .map(|t| t.sink.clone())
            .collect();
        for sink in sinks {
            let graph = delivery_graph(sink);
            self.register_workflow(graph.id.clone(), graph)?;
        }
        Ok(())
    }
}
fn delivery_graph(sink: String) -> Graph {
    let id = child(&sink);
    let node = MessagingTask {
        kind: Kind::Notify,
        sink,
        max: 1,
        producer: None,
        mode: Mode::FinalOnly,
        delivery_input: true,
        keyed_child: None,
    }
    .node("send".into());
    Graph {
        id,
        version: "1".into(),
        start: "send".into(),
        max_steps: 1,
        input: Contract::typed::<DeliveryInput>(),
        output: node.output.clone(),
        nodes: BTreeMap::from([(node.id.clone(), node)]),
    }
}
struct Audience<'a> {
    agent: &'a str,
    surface: &'a str,
    caller: &'a str,
    conversation: &'a str,
    shared: bool,
    thread: &'a str,
}
impl<S: RunStore> Application<'_, S> {
    fn message_store(&self) -> Result<&dyn agent360_core::StateStore> {
        self.runtime.store().state_store().ok_or_else(denied)
    }
    fn message_scope(&self, name: &str) -> Result<String> {
        Ok(format!(
            "{}:{name}",
            self.workspace.scope(self.application_name())?
        ))
    }
    pub(crate) fn verify_origin(&self, ctx: &Invocation, shared: bool) -> Result<bool> {
        ctx.check_control()?;
        check(
            ctx.explicit_reply
                && ctx.shared_reply == shared
                && ctx.parent_run.is_none()
                && ctx.application == self.settings.application,
        )?;
        let agent = ctx.addressed_agent.as_deref().ok_or_else(denied)?;
        let surface = ctx.reply_surface.as_deref().ok_or_else(denied)?;
        let thread = ctx
            .reply_thread
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(denied)?;
        self.check_binding(agent, surface)?;
        let caller = VerifiedCaller::new(&ctx.caller)?;
        let id = ctx.conversation.as_deref().ok_or_else(denied)?;
        let key = json!([ctx.application, ctx.caller, surface, thread]).to_string();
        check(
            self.conversations
                .as_ref()
                .ok_or_else(denied)?
                .load(crate::constants::SURFACE_MAPPING_SCOPE, &key)?
                .is_some_and(|s| s.value == id),
        )?;
        check(self.conversation(&caller, id)?.user_id == ctx.user_id)?;
        let permitted = self
            .shared_policy
            .is_some_and(|p| p(agent, surface, thread, &ctx.caller));
        if shared {
            check(permitted)?;
        }
        match self.surface(surface)? {
            ChatSurface::Web => {
                check(shared == permitted)?;
                Ok(self.settings.resumable_streams
                    && ctx.content_stream
                    && self.surface_converter(surface)?.incremental())
            }
            ChatSurface::Slack => {
                let [team, channel, ts]: [String; 3] =
                    serde_json::from_str(thread).map_err(|_| denied())?;
                check(!team.is_empty() && !ts.is_empty() && !channel.is_empty())?;
                let private = self
                    .private_policy
                    .is_some_and(|p| p(agent, surface, thread, &ctx.caller));
                check(private != shared)?;
                if !shared {
                    let linked = self
                        .runtime
                        .store()
                        .state_store()
                        .ok_or_else(denied)?
                        .list(crate::constants::SURFACE_USERS_SCOPE)?
                        .iter()
                        .any(|(_, row)| {
                            let v = &row.value;
                            v["application"] == ctx.application
                                && v["installation"] == team
                                && v["surface"] == surface
                                && v["principal"] == ctx.caller
                                && v["user_id"].as_str() == ctx.user_id.as_deref()
                        });
                    check(linked && !permitted)?;
                }
                Ok(false)
            }
        }
    }
    /// Explicit private Slack audience verification, independent of channel naming conventions.
    pub fn set_private_reply_policy(&mut self, p: SharedPolicy) {
        self.private_policy = Some(p);
    }
    pub(crate) fn push_frame(&self, ctx: &Invocation, shared: bool, frame: Value) -> Result<()> {
        check(self.verify_origin(ctx, shared)?)?;
        let scope = self.message_scope("frames")?;
        let store = self.message_store()?;
        let old = store.load(&scope, &ctx.run_id)?;
        let mut frames = old
            .as_ref()
            .and_then(|v| v.value.as_array())
            .cloned()
            .unwrap_or_default();
        check(frames.len() < 64 && (frames.is_empty() || ctx.attempt <= 1))?;
        frames.push(frame);
        // Region caps UI operations at 64 KiB. Text snapshots have an independent bound.
        check(json!(frames).to_string().len() <= 512 * 1024)?;
        store.compare_exchange(&scope, &ctx.run_id, old.map(|v| v.revision), json!(frames))?;
        Ok(())
    }
    pub fn message_frames(
        &self,
        caller: &VerifiedCaller,
        id: &str,
        after: usize,
    ) -> Result<Vec<Value>> {
        let run = self.inspect_run(id, caller)?;
        if !self.settings.resumable_streams
            || !run.context.content_stream
            || !run.context.explicit_reply
        {
            return Ok(vec![]);
        }
        check(caller.id() == run.context.caller)?;
        self.verify_origin(&run.context, run.context.shared_reply)?;
        let frames = self
            .message_store()?
            .load(&self.message_scope("frames")?, id)?
            .map(|v| v.value)
            .unwrap_or(json!([]));
        Ok(frames
            .as_array()
            .ok_or_else(denied)?
            .iter()
            .enumerate()
            .skip(after)
            .map(|(i, v)| json!({"sequence":i+1,"run_id":id,"content":v}))
            .collect())
    }
    fn bind_view(&self, card: &Card, audience: &Audience<'_>, commit: bool) -> Result<Value> {
        let view = card.render()?;
        let mut output = view.clone();
        let mut intents = Vec::new();
        fn walk(node: &mut Value, intents: &mut Vec<Value>) -> Result<()> {
            if node["kind"] == "Button" {
                let token = TraceContext::fresh().trace_id;
                intents.push(json!({"id":node["id"],"name":node["event"],"token":token}));
                node["token"] = json!(token);
                node.as_object_mut().ok_or_else(denied)?.remove("event");
            }
            if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
                for child in children {
                    walk(child, intents)?;
                }
            }
            Ok(())
        }
        walk(&mut output["root"], &mut intents)?;
        for i in &intents {
            check(
                self.message_actions
                    .contains_key(i["name"].as_str().ok_or_else(denied)?),
            )?;
        }
        let converter = self.surface_converter(audience.surface)?;
        let output = convert::convert_or_fallback(card, output, converter, !intents.is_empty())?;
        for intent in &intents {
            check(includes_token(
                &output,
                intent["token"].as_str().ok_or_else(denied)?,
            ))?;
        }
        if commit {
            for intent in intents {
                let token = intent["token"].as_str().ok_or_else(denied)?;
                let grant = json!({"id":intent["id"],"name":intent["name"],"ui":view["surface"],"agent":audience.agent,"surface":audience.surface,"caller":audience.caller,"conversation":audience.conversation,"thread":audience.thread,"shared":audience.shared,"expires":agent360_core::unix_time_ms()+900000});
                self.message_store()?.compare_exchange(
                    &self.message_scope("actions")?,
                    token,
                    None,
                    grant,
                )?;
            }
        }
        Ok(output)
    }
    pub(crate) fn presentation(&self, run: &crate::GraphRun) -> Result<Value> {
        if !run.context.explicit_reply {
            return Ok(reply_content(run));
        }
        self.verify_origin(&run.context, run.context.shared_reply)?;
        let record = self
            .message_store()?
            .load(&self.message_scope("reply")?, &run.id)?
            .ok_or_else(denied)?;
        let mut content = reply_content(run);
        if content.is_array() {
            return Ok(record.value["content"].clone());
        }
        content["ui"] = record.value["content"].clone();
        Ok(content)
    }
    pub(crate) fn render_reply(
        &self,
        ctx: &Invocation,
        shared: bool,
        view: Value,
    ) -> Result<Value> {
        self.verify_origin(ctx, shared)?;
        let audience = Audience {
            agent: ctx.addressed_agent.as_deref().ok_or_else(denied)?,
            surface: ctx.reply_surface.as_deref().ok_or_else(denied)?,
            thread: ctx.reply_thread.as_deref().ok_or_else(denied)?,
            caller: &ctx.caller,
            conversation: ctx.conversation.as_deref().ok_or_else(denied)?,
            shared,
        };
        let scope = self.message_scope("reply")?;
        let store = self.message_store()?;
        if let Some(old) = store.load(&scope, &ctx.run_id)? {
            check(old.value["source"] == view && old.value["step"] == ctx.step_id)?;
            return Ok(old.value["content"].clone());
        }
        let card: Card = serde_json::from_value(view.clone()).map_err(|_| denied())?;
        let output = self.bind_view(&card, &audience, true)?;
        store.compare_exchange(
            &scope,
            &ctx.run_id,
            None,
            json!({"step":ctx.step_id,"source":view,"content":output}),
        )?;
        Ok(output)
    }
    pub(crate) fn notification_view(
        &self,
        raw: &Value,
        t: &agent360_core::ResolvedNotification,
        commit: bool,
    ) -> Result<Value> {
        let mut value = json!(t);
        if let Some(ui) = raw.get("ui") {
            let card: Card = serde_json::from_value(ui.clone()).map_err(|_| denied())?;
            check(card.fallback == t.text)?;
            let audience = Audience {
                agent: &t.agent,
                surface: &t.surface,
                caller: &t.principal,
                conversation: &t.conversation_id,
                thread: t.thread_ref.as_deref().unwrap_or(""),
                shared: false,
            };
            let rendered = self.bind_view(&card, &audience, commit)?;
            check(rendered["deleted"] != true)?;
            value["a2ui"] = json!(card.a2ui);
            value["ui"] = rendered;
        }
        Ok(value)
    }
    /// Consume an opaque action once. All authorization data comes from persisted delivery state.
    pub fn message_action(
        &self,
        caller: &VerifiedCaller,
        surface: &str,
        thread: &str,
        token: &str,
    ) -> Result<()> {
        check(token.len() == 32 && token.bytes().all(|c| c.is_ascii_hexdigit()))?;
        let store = self.message_store()?;
        let scope = self.message_scope("actions")?;
        let record = store.load(&scope, token)?.ok_or_else(denied)?;
        let v = record.value;
        let field = |key: &str| v[key].as_str().ok_or_else(denied);
        check(
            v["surface"] == surface
                && v["expires"]
                    .as_u64()
                    .is_some_and(|e| e > agent360_core::unix_time_ms()),
        )?;
        let agent = field("agent")?;
        self.check_binding(agent, surface)?;
        if v["shared"] == true {
            check(
                self.shared_policy
                    .is_some_and(|p| p(agent, surface, thread, caller.id())),
            )?;
        } else {
            check(caller.id() == field("caller")?)?;
            if matches!(self.surface(surface)?, ChatSurface::Slack) && !field("thread")?.is_empty()
            {
                check(
                    self.private_policy
                        .is_some_and(|p| p(agent, surface, thread, caller.id())),
                )?;
            }
        }
        let id = field("conversation")?;
        let owner = VerifiedCaller::new(field("caller")?)?;
        let key = json!([self.settings.application, owner.id(), surface, thread]).to_string();
        check(
            !thread.is_empty()
                && (field("thread")?.is_empty() || field("thread")? == thread)
                && self
                    .conversations
                    .as_ref()
                    .ok_or_else(denied)?
                    .load(crate::constants::SURFACE_MAPPING_SCOPE, &key)?
                    .is_some_and(|s| s.value == id),
        )?;
        let history = self.conversation(&owner, id)?;
        check(
            history
                .messages
                .iter()
                .rev()
                .find(|m| m.author == agent)
                .is_some_and(|m| includes_token(&m.content, token)),
        )?;
        let event = json!({"version":"1.0","action":{"name":field("name")?,"surfaceId":field("ui")?,"sourceComponentId":field("id")?,"timestamp":chrono::Utc::now().to_rfc3339(),"context":{}}});
        check(content::valid_event(&event))?;
        let handler = self
            .message_actions
            .get(field("name")?)
            .ok_or_else(denied)?;
        self.authorize(
            caller,
            crate::Operation::MessageAction {
                name: field("name")?.into(),
                agent: agent.into(),
                surface: surface.into(),
                thread: thread.into(),
            },
        )?;
        store.compare_exchange(&scope, token, Some(record.revision), json!({"used":true}))?;
        handler(caller, id)
    }
}

fn includes_token(value: &Value, token: &str) -> bool {
    match value {
        Value::Object(obj) => obj.iter().any(|(k, v)| {
            (matches!(k.as_str(), "token" | "value") && v == token) || includes_token(v, token)
        }),
        Value::Array(items) => items.iter().any(|v| includes_token(v, token)),
        _ => false,
    }
}
pub fn reply_content(run: &crate::GraphRun) -> Value {
    let output = run.output.clone().unwrap_or_default();
    if run.context.explicit_reply {
        output["content"].clone()
    } else {
        output
    }
}
