//! Select one preset at a time. Nothing in this module starts an adapter.
/// Prebuilt structural steps, accepted only at the two ends of a typed workflow.
#[derive(Clone, Copy)]
pub struct Start(());
#[derive(Clone, Copy)]
pub struct End(());
pub const START: Start = Start(());
pub const END: End = End(());

pub const SLACK_MESSAGE: crate::TriggerPreset = crate::TriggerPreset {
    id: "slack-message",
    label: "Slack Message",
    surface: crate::ChatSurfaceKind::Slack,
};

/// Select this preset in the composition root. Creating the value grants no access.
#[derive(Clone, Copy)]
pub struct Reply(());
pub const REPLY: Reply = Reply(());
impl Reply {
    pub fn text(self, id: &str) -> crate::TypedStep<String, crate::messaging::Reply> {
        crate::messaging::reply(id).text()
    }
}
impl crate::ProjectBuilder {
    pub fn reply(self, _: Reply, src: crate::ProjectSource) -> Self {
        self.selected_builtin("sdk.reply", Some(src))
    }
}
impl crate::ProjectBindings<'_> {
    pub fn reply(&mut self) -> crate::Result<Reply> {
        self.require_step("sdk.reply")?;
        Ok(REPLY)
    }
}

use crate::authoring::McpServer;
use crate::{
    Callable, ConnectedApp, Effect, Error, Graph, Invocation, JsonSchema, ProjectAgent,
    ProjectSource, Result, RunProject, Tool, ToolDefinition, TypedStep, WorkflowBuilder,
    isolation::{Grant, Workspace},
    messaging::{Content, Destination, Notice},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
pub const CATALOG: &[(&str, &str)] = &[
    ("agent", "summarize"),
    ("agent", "extract"),
    ("function", "extract"),
    ("tool", "recall"),
    ("tool", "workspace.list"),
    ("tool", "workspace.read"),
    ("tool", "workspace.write"),
    ("step", crate::START_ID),
    ("step", crate::END_ID),
    ("step", "generate-response"),
    ("step", "sdk.conditional"),
    ("step", "sdk.parallel"),
    ("step", "sdk.collect"),
    ("step", "sdk.for-each"),
    ("step", "sdk.iterate"),
    ("step", "sdk.reply"),
    ("step", "sdk.notify"),
    ("step", "sdk.notify-group"),
    ("workflow", "digest"),
    ("connected-app", "calendar"),
    ("mcp-server", "scheduling"),
    ("channel-event", "slack-message"),
];

pub fn summary(
    id: &str,
    model: &str,
    source: ProjectSource,
    prompt: ProjectSource,
) -> ProjectAgent {
    ProjectAgent::new(id, source, prompt, model)
        .preset(
            "Summarize the supplied material concisely. Preserve facts and distinguish unknowns.",
        )
        .display_name("Summarizer")
        .max_model_calls(1)
}
pub fn extractor(
    id: &str,
    model: &str,
    source: ProjectSource,
    prompt: ProjectSource,
) -> ProjectAgent {
    ProjectAgent::new(id, source, prompt, model)
        .preset("Extract supported facts into the requested schema. Do not guess missing values.")
        .display_name("Structured extraction")
        .max_model_calls(1)
}
pub fn extract<T: JsonSchema + Serialize + DeserializeOwned + 'static>(
    agent: &str,
) -> Callable<String, T> {
    Callable::agent(agent)
}
pub fn calendar(adapter: &str) -> Result<ConnectedApp> {
    ConnectedApp::builder("calendar")
        .adapter_ref(adapter)
        .operation::<String, Vec<String>>("list", ["calendar.read"])
        .build()
}
pub fn scheduling(endpoint: &str) -> Result<McpServer> {
    McpServer::builder("scheduling")
        .endpoint_ref(endpoint)
        .tool::<String, Vec<String>>("availability")
        .requires_app("availability", "calendar", ["calendar.read"])
        .build()
}

#[derive(Clone, Copy)]
pub struct NotifyGroup(());
pub const NOTIFY_GROUP: NotifyGroup = NotifyGroup(());
impl crate::ProjectBuilder {
    pub fn notify(self, src: ProjectSource) -> Self {
        self.selected_builtin("sdk.notify", Some(src))
    }
    pub fn notify_group(self, _: NotifyGroup, src: ProjectSource) -> Self {
        self.selected_builtin("sdk.notify-group", Some(src))
    }
}
impl crate::ProjectBindings<'_> {
    pub fn notify_group(&mut self) -> Result<NotifyGroup> {
        self.require_step("sdk.notify-group")?;
        Ok(NOTIFY_GROUP)
    }
}
pub fn digest(
    id: &str,
    summary: &str,
    _selected: NotifyGroup,
    sink: &str,
    recipients: Vec<String>,
    reviewer: &str,
) -> Result<Graph> {
    if recipients.is_empty()
        || recipients.len() > 16
        || recipients.iter().any(|r| r.trim().is_empty())
        || recipients
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != recipients.len()
        || reviewer.trim().is_empty()
    {
        return Err(denied());
    }
    let count = recipients.len();
    let notices = TypedStep::<String, Vec<Notice>>::bound(
        "address",
        crate::TypedTask::new(move |body: String| {
            Ok(recipients
                .iter()
                .map(|r| Notice::new(Destination::new_conversation(r), Content::text(&body)))
                .collect::<Vec<_>>())
        }),
        Effect::Pure,
    );
    WorkflowBuilder::new(id)
        .then(Callable::<String, String>::agent(summary).as_step("summarize", Effect::Reconcile))
        .then(notices)
        .then(crate::messaging::notify_group("send", sink, count.max(2)).review_if(true, reviewer))
        .build()
}

fn denied() -> Error {
    Error("resource unavailable".into())
}
type Action = Arc<dyn Fn(&Invocation, Value) -> Result<Value> + Send + Sync>;
struct ResourceTool {
    description: ToolDefinition,
    action: Action,
}
impl Tool for ResourceTool {
    fn definition(&self) -> ToolDefinition {
        self.description.clone()
    }
    fn validate_input(&self, input: &Value) -> Result<()> {
        let fields = input.as_object().ok_or_else(denied)?;
        let allowed = self.description.input_schema["properties"]
            .as_object()
            .ok_or_else(denied)?;
        if fields.len() != allowed.len()
            || !fields
                .iter()
                .all(|(k, v)| allowed.contains_key(k) && v.is_string())
        {
            return Err(denied());
        }
        Ok(())
    }
    fn invoke(&self, _: Value) -> Result<Value> {
        Err(denied())
    }
    fn invoke_scoped(&self, input: Value, ctx: &Invocation, _: RunProject<'_>) -> Result<Value> {
        ctx.check_control()?;
        if ctx.caller.is_empty() || ctx.application.is_empty() || ctx.run_id.is_empty() {
            return Err(denied());
        }
        self.validate_input(&input)?;
        (self.action)(ctx, input)
    }
}
fn resource(id: &str, fields: &[&str], action: Action) -> (String, Arc<dyn Tool>) {
    let properties = fields
        .iter()
        .map(|name| (name.to_string(), json!({"type":"string"})))
        .collect::<serde_json::Map<_, _>>();
    (
        id.into(),
        Arc::new(ResourceTool {
            description: ToolDefinition {
                name: id.into(),
                description: id.replace('.', " "),
                input_schema: json!({"type":"object","properties":properties,"required":fields,"additionalProperties":false}),
            },
            action,
        }),
    )
}
/// The authorized host resolves the caller and agent. Neither is model input.
pub fn recall(
    id: &str,
    read: impl Fn(&Invocation) -> Result<Vec<String>> + Send + Sync + 'static,
) -> (String, Arc<dyn Tool>) {
    resource(
        id,
        &[],
        Arc::new(move |ctx, _| {
            let rows = read(ctx)?;
            if rows.len() > 100 || rows.iter().map(String::len).sum::<usize>() > 65536 {
                return Err(denied());
            }
            Ok(json!(rows))
        }),
    )
}
#[derive(Clone, Copy)]
pub enum WorkspaceOperation {
    List,
    Read,
    Write,
}
pub fn workspace(
    id: &str,
    op: WorkspaceOperation,
    workspace: Arc<Mutex<Workspace>>,
    authorize: impl Fn(&Invocation) -> Result<Grant> + Send + Sync + 'static,
    review: impl Fn(&Invocation, &crate::isolation::PatchSet) -> bool + Send + Sync + 'static,
) -> (String, Arc<dyn Tool>) {
    let fields: &[&str] = match op {
        WorkspaceOperation::List => &[],
        WorkspaceOperation::Read => &["path"],
        WorkspaceOperation::Write => &["path", "text"],
    };
    resource(
        id,
        fields,
        Arc::new(move |ctx, v| {
            let grant = authorize(ctx)?;
            let mut ws = workspace.lock().map_err(|_| denied())?;
            let path = || v["path"].as_str().ok_or_else(denied);
            match op {
                WorkspaceOperation::List => Ok(json!(ws.list(&grant)?)),
                WorkspaceOperation::Read => {
                    let text = ws.open(&grant, path()?)?;
                    if text.len() > 65536 {
                        return Err(denied());
                    }
                    Ok(json!(text))
                }
                WorkspaceOperation::Write => {
                    let text = v["text"].as_str().ok_or_else(denied)?;
                    if text.len() > 65536 {
                        return Err(denied());
                    }
                    let patch =
                        ws.propose(&grant, [(path()?.to_string(), text.to_string())].into())?;
                    let approval = patch.review(|change| review(ctx, change))?;
                    ctx.check_control()?;
                    let current = authorize(ctx)?;
                    Ok(json!({"revision":ws.apply(&current,patch,approval)?.revision}))
                }
            }
        }),
    )
}

// Macro descriptors share the existing value names. Use the actual item path,
// so importing a preset under another name does not change its identity.
macro_rules! steps {
    ($($item:ident => $id:expr),+ $(,)?) => {$(
        #[allow(non_snake_case)]
        #[doc(hidden)]
        pub mod $item {
            pub fn select_step(builder:crate::ProjectBuilder)->crate::Result<crate::ProjectBuilder>{
                Ok(builder.selected_builtin($id,None))
            }
        }
    )+};
}
steps! {
START=>crate::START_ID, END=>crate::END_ID,
CONDITIONAL=>"sdk.conditional", PARALLEL=>"sdk.parallel", COLLECT=>"sdk.collect",
FOR_EACH=>"sdk.for-each", ITERATE=>"sdk.iterate", CALL_AGENT=>"generate-response",REPLY=>"sdk.reply",NOTIFY_GROUP=>"sdk.notify-group", NOTIFY=>"sdk.notify"}

macro_rules! triggers {
    ($($id:ident=>$kind:ident),+ $(,)?) => {$(
        pub const $id:crate::TriggerKind=crate::TriggerKind::$kind;
        #[doc(hidden)]
        #[allow(non_snake_case)]
        pub mod $id {
            pub fn select_trigger(builder:crate::ProjectBuilder)->crate::Result<crate::ProjectBuilder>{
                builder.trigger_type(super::$id)
            }
        }
    )+};
}
triggers! {CRON=>Cron, WEBHOOK=>Webhook, USER_MESSAGE=>UserMessage,USER_ACTION=>UserAction}

/// Bind one approved usage to a host resolver. Never accept ownership or approval from arguments.
pub fn mounted_file(
    id: &str,
    op: crate::mounted::Files,
    resolve: impl Fn(&Invocation) -> Result<(Arc<crate::mounted::Lease>, crate::mounted::Scope, String)>
    + Send
    + Sync
    + 'static,
    review: impl Fn(&Invocation, &crate::mounted::Patch) -> bool + Send + Sync + 'static,
) -> (String, Arc<dyn Tool>) {
    use crate::mounted::Files;
    let fields: &[&str] = if op == Files::ProposeWrite {
        &["path", "text"]
    } else {
        &["path"]
    };
    resource(
        id,
        fields,
        Arc::new(move |ctx, v| {
            let (l, s, key) = resolve(ctx)?;
            if s.run != ctx.run_id || s.subject != ctx.caller {
                return Err(denied());
            }
            let workspace = l.workspace(&s)?;
            let fs = workspace.filesystem();
            if !fs.tools()?.contains(&op) {
                return Err(denied());
            }
            let path = v["path"].as_str().ok_or_else(denied)?;
            match op {
                Files::List => Ok(json!(fs.read_dir(path)?)),
                Files::Read => {
                    let f = fs.read_file(path)?;
                    if f.data.len() > 65536 {
                        return Err(denied());
                    }
                    Ok(json!(String::from_utf8(f.data).map_err(|_| denied())?))
                }
                Files::Delete | Files::ProposeWrite => {
                    let patch = if op == Files::Delete {
                        fs.propose_delete(&key, path)?
                    } else {
                        let text = v["text"].as_str().ok_or_else(denied)?;
                        if text.len() > 65536 {
                            return Err(denied());
                        }
                        fs.propose_write(&key, path, text.as_bytes().to_vec())?
                    }
                    .review(|p| review(ctx, p))?;
                    ctx.check_control()?;
                    Ok(json!({"receipt":fs.apply(&patch)?}))
                }
            }
        }),
    )
}
