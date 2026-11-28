//! One naming vocabulary for logs, traces and metrics. Payloads never enter signals.
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, OnceLock},
    time::Instant,
};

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
#[derive(Debug, Clone)]
pub struct Signal {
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
static SINK: OnceLock<Arc<dyn TelemetrySink>> = OnceLock::new();
/// Optional caller-installed metrics/trace bridge. Install once before starting work.
pub fn install(sink: Arc<dyn TelemetrySink>) -> Result<(), Arc<dyn TelemetrySink>> {
    SINK.set(sink)
}
pub struct Operation {
    context: TraceContext,
    parent: Option<String>,
    name: &'static str,
    start: Instant,
    outcome: &'static str,
    span: tracing::Span,
}
impl Operation {
    pub fn start(name: &'static str) -> Self {
        Self::create(name, TraceContext::fresh(), None, None)
    }
    pub fn continue_from(name: &'static str, parent: &TraceContext) -> Self {
        if TraceContext::parse(&parent.header()).is_none() {
            return Self::start(name);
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
        let trace = tracing::info_span!(parent:span.and_then(tracing::Span::id),SIGNAL,operation=name,trace_id=%context.trace_id,span_id=%context.span_id,parent_span_id=parent.as_deref().unwrap_or(""));
        Self {
            context,
            parent,
            name,
            start: Instant::now(),
            outcome: FAILURE,
            span: trace,
        }
    }
    pub fn context(&self) -> TraceContext {
        self.context.clone()
    }
    pub fn outcome(&mut self, outcome: &'static str) {
        self.outcome = outcome;
    }
    pub fn success(&mut self) {
        self.outcome = SUCCESS;
    }
}
impl Drop for Operation {
    fn drop(&mut self) {
        let signal = Signal {
            context: self.context.clone(),
            parent_span_id: self.parent.clone(),
            operation: self.name,
            outcome: self.outcome,
            duration_seconds: self.start.elapsed().as_secs_f64(),
            count_metric: COUNT,
            duration_metric: DURATION,
            count: 1,
        };
        self.span.in_scope(||tracing::info!(name:SIGNAL,operation=signal.operation,outcome=signal.outcome,duration_seconds=signal.duration_seconds,count=signal.count,"operation completed"));
        if let Some(sink) = SINK.get() {
            sink.record(signal);
        }
    }
}

pub fn propagation_key(application: &str, run: &str) -> String {
    serde_json::to_string(&(application, run)).expect("string tuple serialization")
}

#[cfg(test)]
mod tests {
    use super::*;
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
    }
}
