//! One naming vocabulary for logs, traces and metrics. Payloads never enter signals.
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, OnceLock},
    time::Instant,
};

pub const WORKSPACE: &str = "agent360.workspace";
pub const SANDBOX: &str = "agent360.sandbox";
pub const POLICY: &str = "agent360.policy";
pub const PROVIDER_HTTP: &str = "agent360.provider.http";
pub const PROVIDER_PARSE: &str = "agent360.provider.parse";
pub const TOOL_VALIDATE: &str = "agent360.tool.validate";
pub const SLACK_QUEUE: &str = "agent360.slack.queue";
pub const SLACK_STATUS: &str = "agent360.slack.status";
pub const SLACK_WORK: &str = "agent360.slack.work";
pub const REPLY: &str = "agent360.reply";
pub const ADMIN: &str = "agent360.admin";
pub const RETRY: &str = "agent360.retry";
pub const QUEUED: &str = "queued";
pub const FALLBACK: &str = "fallback";
pub const RUN: &str = "agent360.run";
pub const WORKFLOW: &str = "agent360.workflow";
pub const STEP: &str = "agent360.step";
pub const CHECKPOINT: &str = "agent360.checkpoint";
pub const RECONCILIATION: &str = "agent360.reconciliation";
pub const APPROVAL: &str = "agent360.approval";
pub const DISPATCH: &str = "agent360.dispatch";
pub const MODEL: &str = "agent360.model";
pub const TOOL: &str = "agent360.tool";
pub const AGENT: &str = "agent360.agent";
pub const SUBWORKFLOW: &str = "agent360.subworkflow";
pub const DELEGATION: &str = "agent360.delegation";
pub const PYTHON: &str = "agent360.python";
pub const MEMORY: &str = "agent360.memory";
pub const STARTUP: &str = "agent360.startup";
pub const CONFIGURATION: &str = "agent360.configuration";
pub const HTTP: &str = "agent360.http";
pub const CLI: &str = "agent360.cli";
pub const IDENTITY: &str = "agent360.identity";
pub const SLACK_ACCEPT: &str = "agent360.slack.accept";
pub const SLACK_SOCKET: &str = "agent360.slack.socket";
pub const SLACK_AUTH: &str = "agent360.slack.auth";
pub const DELIVERY: &str = "agent360.delivery";
pub const STORAGE_OPEN: &str = "agent360.storage.open";
pub const STORAGE_READ: &str = "agent360.storage.read";
pub const STORAGE_WRITE: &str = "agent360.storage.write";
pub const SCHEDULER: &str = "agent360.scheduler";
pub const REJECTED: &str = "rejected";
pub const CANCELLED: &str = "cancelled";
mod application_log;
pub use application_log::{ApplicationLog, application_log};
mod diagnostics;
pub use diagnostics::{Reason, observe_model, policy_fallback};
pub mod metrics;
pub mod vocabulary;
thread_local! {
    static CURRENT_CONTEXT: std::cell::RefCell<Option<TraceContext>> = const { std::cell::RefCell::new(None) };
}

/// Synchronous context scope. This guard must never cross an await or move to another thread.
pub struct ContextGuard {
    previous: Option<TraceContext>,
    _local: std::marker::PhantomData<std::rc::Rc<()>>,
}
impl Drop for ContextGuard {
    fn drop(&mut self) {
        CURRENT_CONTEXT.with(|current| *current.borrow_mut() = self.previous.take());
    }
}
pub const SIGNAL: &str = "agent360.signal";
pub const COUNT: &str = "agent360.operations.total";
pub const DURATION: &str = "agent360.operation.duration_seconds";
pub const OPERATION_KEY: &str = "operation";
pub const OUTCOME_KEY: &str = "outcome";
pub const TRACE_ID_KEY: &str = "trace_id";
pub const SPAN_ID_KEY: &str = "span_id";
pub const PARENT_SPAN_ID_KEY: &str = "parent_span_id";
pub const TRACEPARENT: &str = "traceparent";
pub const TRACE_SCOPE: &str = "telemetry_context";
pub const SUCCESS: &str = "success";
pub const FAILURE: &str = "failure";
pub const PAUSED: &str = "paused";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceContext {
    pub trace_id: String,
    pub span_id: String,
    pub sampled: bool,
}
fn valid_hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        && s.bytes().any(|b| b != b'0')
}
fn random_hex<const N: usize>() -> String {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("OS randomness required for trace context");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
impl TraceContext {
    pub fn enter(&self) -> ContextGuard {
        let previous = CURRENT_CONTEXT.with(|current| current.replace(Some(self.clone())));
        ContextGuard {
            previous,
            _local: std::marker::PhantomData,
        }
    }
    pub fn fresh() -> Self {
        Self {
            trace_id: random_hex::<16>(),
            span_id: random_hex::<8>(),
            sampled: true,
        }
    }
    /// Version 00 W3C traceparent. Only call at an explicitly trusted boundary.
    pub fn parse(header: &str) -> Option<Self> {
        let parts: Vec<_> = header.split('-').collect();
        if parts.len() != 4
            || parts[0] != "00"
            || !valid_hex(parts[1], 32)
            || !valid_hex(parts[2], 16)
            || parts[3].len() != 2
        {
            return None;
        }
        let flags = u8::from_str_radix(parts[3], 16).ok()?;
        if !parts[3]
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return None;
        }
        Some(Self {
            trace_id: parts[1].into(),
            span_id: parts[2].into(),
            sampled: flags & 1 == 1,
        })
    }
    pub fn header(&self) -> String {
        format!(
            "00-{}-{}-{:02x}",
            self.trace_id,
            self.span_id,
            u8::from(self.sampled)
        )
    }
    pub fn child(&self) -> Self {
        Self {
            trace_id: self.trace_id.clone(),
            span_id: random_hex::<8>(),
            sampled: self.sampled,
        }
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct WorkspaceEvidence {
    pub lease: String,
    pub operation: String,
    pub consumer: String,
    pub adapter: &'static str,
    pub bytes: usize,
    pub cleanup: &'static str,
}
#[derive(Debug, Clone, Serialize)]
pub struct Signal {
    pub key_step: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity: Option<Activity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<WorkspaceEvidence>,
    pub reason: Option<Reason>,
    pub started_ms: u64,
    pub run_id: Option<String>,
    pub execution_id: Option<String>,
    pub trigger: Option<&'static str>,
    pub link: Option<TraceContext>,
    pub context: TraceContext,
    pub parent_span_id: Option<String>,
    pub operation: &'static str,
    pub outcome: &'static str,
    pub duration_seconds: f64,
    pub count_metric: &'static str,
    pub duration_metric: &'static str,
    pub count: u64,
}
impl Signal {
    /// Trace identifiers are intentionally absent from metric dimensions.
    pub fn metric_labels(&self) -> [(&'static str, &'static str); 2] {
        [(OPERATION_KEY, self.operation), (OUTCOME_KEY, self.outcome)]
    }
}
pub trait TelemetrySink: Send + Sync {
    fn record(&self, signal: Signal);
}
static HOST_SINK: OnceLock<Arc<dyn TelemetrySink>> = OnceLock::new();
/// Register host collection independently of a caller's SDK telemetry sink.
pub fn install_host(sink: Arc<dyn TelemetrySink>) -> Result<(), Arc<dyn TelemetrySink>> {
    HOST_SINK.set(sink)
}
static SINK: OnceLock<Arc<dyn TelemetrySink>> = OnceLock::new();
/// Optional caller-installed metrics/trace bridge. Install once before starting work.
pub fn install(sink: Arc<dyn TelemetrySink>) -> Result<(), Arc<dyn TelemetrySink>> {
    SINK.set(sink)
}
#[derive(Debug, Clone, Serialize, Default)]
pub struct Activity {
    pub target: Option<String>,
    pub turn: Option<usize>,
    pub attempt: Option<usize>,
    pub call: Option<usize>,
    pub tool: Option<String>,
    pub question_ref: Option<String>,
    pub reply_ref: Option<String>,
}
/// Only opaque message identifiers, never message content.
pub fn message_ref(message_id: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(message_id.as_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub fn tool_label(name: &str) -> Option<&str> {
    (!name.is_empty()
        && name.len() <= 96
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b)))
    .then_some(name)
}
/// Shared by new operations and read-time estimates for pre-flag traces.
/// Importance is a span attribute, never a metric dimension.
pub fn key_step(operation: &str, outcome: &str, diagnostic: bool) -> bool {
    diagnostic
        || matches!(
            outcome,
            FAILURE | FALLBACK | REJECTED | CANCELLED | PAUSED | QUEUED
        )
        || matches!(
            operation,
            DISPATCH
                | RUN
                | WORKFLOW
                | STEP
                | AGENT
                | MODEL
                | TOOL
                | SUBWORKFLOW
                | DELEGATION
                | RETRY
                | APPROVAL
                | REPLY
                | DELIVERY
                | SLACK_ACCEPT
                | SLACK_WORK
                | SCHEDULER
        )
}

pub struct Operation {
    key_step_override: Option<bool>,
    activity: Option<Activity>,
    workspace: Option<WorkspaceEvidence>,
    execution_id: Option<String>,
    reason: Option<Reason>,
    run_id: Option<String>,
    trigger: Option<&'static str>,
    link: Option<TraceContext>,
    started_ms: u64,
    context: TraceContext,
    parent: Option<String>,
    name: &'static str,
    start: Instant,
    outcome: &'static str,
    span: tracing::Span,
}
impl Operation {
    pub fn start(name: &'static str) -> Self {
        match CURRENT_CONTEXT.with(|current| current.borrow().clone()) {
            Some(parent) => Self::continue_from(name, &parent),
            None => Self::create(name, TraceContext::fresh(), None, None),
        }
    }
    pub fn continue_from(name: &'static str, parent: &TraceContext) -> Self {
        if TraceContext::parse(&parent.header()).is_none() {
            return Self::create(name, TraceContext::fresh(), None, None);
        }
        Self::create(name, parent.child(), Some(parent.span_id.clone()), None)
    }
    pub fn child(&self, name: &'static str) -> Self {
        Self::create(
            name,
            self.context.child(),
            Some(self.context.span_id.clone()),
            Some(&self.span),
        )
    }
    fn create(
        name: &'static str,
        context: TraceContext,
        parent: Option<String>,
        span: Option<&tracing::Span>,
    ) -> Self {
        let name = metrics::operation(name);
        let context = if valid_hex(&context.trace_id, 32) && valid_hex(&context.span_id, 16) {
            context
        } else {
            TraceContext::fresh()
        };
        let parent = parent.filter(|id| valid_hex(id, 16));
        let trace = tracing::info_span!(parent:span.and_then(tracing::Span::id),SIGNAL,operation=name,trace_id=%context.trace_id,span_id=%context.span_id,parent_span_id=parent.as_deref().unwrap_or(""));
        metrics::global().started(name);
        Self {
            key_step_override: None,
            activity: None,
            context,
            parent,
            name,
            reason: None,
            workspace: None,
            started_ms: crate::unix_time_ms(),
            run_id: None,
            execution_id: None,
            trigger: None,
            link: None,
            start: Instant::now(),
            outcome: FAILURE,
            span: trace,
        }
    }
    pub(crate) fn initialize_dispatch(context: TraceContext) -> Self {
        Self::create(DISPATCH, context, None, None)
    }
    /// Independent ingress gets a root span. Retransmissions reuse its trace.
    pub fn dispatch(
        root: TraceContext,
        run_id: String,
        trigger: &'static str,
        upstream: Option<TraceContext>,
        replay: bool,
    ) -> Self {
        let mut operation = if replay {
            Self::continue_from(DISPATCH, &root)
        } else {
            Self::initialize_dispatch(root)
        };
        operation.link =
            upstream.filter(|ctx| valid_hex(&ctx.trace_id, 32) && valid_hex(&ctx.span_id, 16));
        operation.run_id = Some(run_id);
        operation.trigger = match trigger {
            "user_message" | "webhook" | "cron" => Some(trigger),
            _ => None,
        };
        operation
    }
    /// Accept registry keys only, never endpoint URLs, IDs supplied by providers or inputs.
    pub fn identify(&mut self, run: &str, parts: &[&str]) {
        if valid_hex(run, 32) {
            self.run_id = Some(run.to_owned())
        }
        if !parts.is_empty() && parts.iter().all(|s| tool_label(s).is_some()) {
            let target = parts.join(".");
            if tool_label(&target).is_some() {
                self.activity.get_or_insert_with(Default::default).target = Some(target);
            }
        }
    }
    pub fn activity(&mut self, run: &str, activity: Activity) {
        if valid_hex(run, 32) {
            self.run_id = Some(run.to_owned())
        }
        let mut activity = activity;
        if activity.target.is_none() {
            activity.target = self.activity.take().and_then(|a| a.target)
        }
        self.activity = Some(activity);
    }
    pub fn context(&self) -> TraceContext {
        self.context.clone()
    }
    /// Attach this operation's context across async task migration without entering a span guard.
    pub fn span(&self) -> tracing::Span {
        self.span.clone()
    }
    pub fn enter_context(&self) -> ContextGuard {
        self.context.enter()
    }
    /// Restore correlation on each poll; no thread-local guard is held across an await.
    pub async fn in_context<F: std::future::Future>(&self, work: F) -> F::Output {
        use tracing::Instrument;
        let mut work = std::pin::pin!(work);
        std::future::poll_fn(|cx| {
            let _context = self.enter_context();
            work.as_mut().poll(cx)
        })
        .instrument(self.span())
        .await
    }
    pub fn execution(&mut self, pin: &crate::catalog::git::RunPin, run: &str) {
        self.execution_id = pin.execution_id(run).ok();
    }
    pub fn outcome(&mut self, outcome: &'static str) {
        self.outcome = outcome;
    }
    pub fn workspace(
        &mut self,
        run: &str,
        [lease, key, consumer]: [&str; 3],
        adapter: &str,
        bytes: usize,
        quarantine: bool,
    ) {
        use sha2::{Digest, Sha256};
        let id = |s: &str| {
            Sha256::digest(s.as_bytes())
                .iter()
                .take(8)
                .map(|v| format!("{v:02x}"))
                .collect::<String>()
        };
        if valid_hex(run, 32) {
            self.run_id = Some(run.into())
        }
        self.workspace = Some(WorkspaceEvidence {
            lease: id(lease),
            operation: id(key),
            consumer: id(consumer),
            adapter: match adapter {
                "local" => "local",
                "docker" => "docker",
                "custom" => "custom",
                _ => "files",
            },
            bytes,
            cleanup: if quarantine {
                "check_required"
            } else {
                "normal"
            },
        });
    }
    /// Override the classification for this operation, including an explicit false.
    pub fn set_key_step(&mut self, value: bool) {
        self.key_step_override = Some(value);
    }
    pub fn reason(&mut self, reason: Reason) {
        self.reason = Some(reason);
    }
    pub fn success(&mut self) {
        self.outcome = SUCCESS;
    }
}

pub fn current_context() -> Option<TraceContext> {
    CURRENT_CONTEXT.with(|current| current.borrow().clone())
}
impl Drop for Operation {
    fn drop(&mut self) {
        let signal = Signal {
            key_step: self.key_step_override.unwrap_or_else(|| {
                key_step(
                    self.name,
                    self.outcome,
                    self.reason.is_some()
                        || self
                            .workspace
                            .as_ref()
                            .is_some_and(|w| w.cleanup == "check_required"),
                )
            }),
            activity: self.activity.take(),
            reason: self.reason,
            workspace: self.workspace.take(),
            started_ms: self.started_ms,
            run_id: self.run_id.take(),
            execution_id: self.execution_id.take(),
            trigger: self.trigger,
            link: self.link.take(),
            context: self.context.clone(),
            parent_span_id: self.parent.clone(),
            operation: metrics::operation(self.name),
            outcome: metrics::outcome(self.outcome),
            duration_seconds: self.start.elapsed().as_secs_f64(),
            count_metric: COUNT,
            duration_metric: DURATION,
            count: 1,
        };
        if let Some(record) = signal.application_log() {
            self.span.in_scope(|| {
                macro_rules! emit {
                    ($level:expr) => {
                        tracing::event!(name:SIGNAL,$level,
                            operation=signal.operation,outcome=signal.outcome,
                            target_name=signal.activity.as_ref().and_then(|a|a.target.as_deref().or(a.tool.as_deref())).unwrap_or(""),
                            turn=signal.activity.as_ref().and_then(|a|a.turn),
                            attempt=signal.activity.as_ref().and_then(|a|a.attempt),
                            call=signal.activity.as_ref().and_then(|a|a.call),
                            trace_id=%signal.context.trace_id,span_id=%signal.context.span_id,
                            reason=signal.reason.map(Reason::code).unwrap_or(""),
                            trigger=signal.trigger.unwrap_or(""),
                            linked_trace_id=signal.link.as_ref().map(|t| t.trace_id.as_str()).unwrap_or(""),
                            duration_seconds=signal.duration_seconds,count=signal.count,
                            "{}",record.message)
                    };
                }
                match record.severity {
                    "ERROR" => emit!(tracing::Level::ERROR),
                    "WARN" => emit!(tracing::Level::WARN),
                    _ => emit!(tracing::Level::INFO),
                }
            });
        }
        metrics::global().completed(&signal);
        if let Some(host) = HOST_SINK.get() {
            host.record(signal.clone());
        }
        if let Some(sink) = SINK.get() {
            sink.record(signal);
        }
    }
}

/// Measure a synchronous boundary without capturing arguments, result bodies or error text.
pub fn observe<T>(name: &'static str, work: impl FnOnce() -> crate::Result<T>) -> crate::Result<T> {
    let mut operation = Operation::start(name);
    let _context = operation.enter_context();
    let result = operation.span.in_scope(work);
    if result.is_ok() {
        operation.success();
    } else if let Err(error) = &result {
        operation.reason(Reason::from_error(error));
    }
    result
}

pub async fn observe_async<T>(
    name: &'static str,
    work: impl std::future::Future<Output = crate::Result<T>>,
) -> crate::Result<T> {
    let mut operation = Operation::start(name);
    let result = operation.in_context(work).await;
    if result.is_ok() {
        operation.success();
    } else if let Err(error) = &result {
        operation.reason(Reason::from_error(error));
    }
    result
}

/// Static classifications only: application, driver and provider error strings may contain data.
pub fn failure_reason(error: &crate::Error) -> &'static str {
    match error.0.as_str() {
        "surface identity is not bound" => "identity_not_linked",
        "surface identity is already bound to another user" => "identity_conflict",
        "surface identity canonical user mismatch" => "identity_mismatch",
        "invalid local bearer token" => "unauthorized",
        "stale state revision" => "state_conflict",
        "revision overflow" => "revision_overflow",
        "Slack installation is not configured" => "installation_mismatch",
        "Slack reply is waiting for its retry window" => "retry_pending",
        "Slack reply requires operator reconciliation" => "reconciliation_required",
        _ if error.0.starts_with("invalid startup settings\n") => "invalid_startup_settings",
        _ => "operation_failed",
    }
}

pub fn propagation_key(application: &str, run: &str) -> String {
    serde_json::to_string(&(application, run)).expect("string tuple serialization")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn error_classification_never_echoes_arbitrary_error_text() {
        for text in [
            "xapp-secret",
            "postgres://user:secret@host/db",
            "private prompt",
            "wss://socket.slack.com/?ticket=secret",
        ] {
            assert_eq!(
                failure_reason(&crate::Error(text.into())),
                "operation_failed"
            );
        }
        assert_eq!(
            failure_reason(&crate::Error("surface identity is not bound".into())),
            "identity_not_linked"
        );
        assert_eq!(
            failure_reason(&crate::Error(
                "invalid startup settings\nprivate override".into()
            )),
            "invalid_startup_settings"
        );
    }
    #[test]
    fn w3c_validation_and_child_context_do_not_accept_malformed_identity() {
        let root = TraceContext::fresh();
        assert_eq!(TraceContext::parse(&root.header()), Some(root.clone()));
        let child = Operation::continue_from(STEP, &root).context();
        assert_eq!(child.trace_id, root.trace_id);
        assert_ne!(child.span_id, root.span_id);
        for header in [
            "00-00000000000000000000000000000000-0000000000000001-01",
            "00-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA-0000000000000001-01",
            "invalid",
        ] {
            assert!(TraceContext::parse(header).is_none());
        }
        let malformed = TraceContext {
            trace_id: "invalid".into(),
            ..root
        };
        let generated = Operation::continue_from(DISPATCH, &malformed).context();
        assert!(TraceContext::parse(&generated.header()).is_some());
        assert_ne!(generated.trace_id, malformed.trace_id);
        let _context = malformed.enter();
        let generated = Operation::start(HTTP).context();
        assert!(TraceContext::parse(&generated.header()).is_some());
    }
}
