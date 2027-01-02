//! Process-local, bounded-cardinality Prometheus metrics. No payloads or identifiers.
use super::*;
use std::{collections::BTreeMap, fmt::Write, sync::Mutex};

const BUCKETS: [f64; 8] = [0.001, 0.005, 0.025, 0.1, 0.5, 1.0, 5.0, 30.0];
#[derive(Default)]
struct Histogram {
    count: u64,
    sum: f64,
    buckets: [u64; 8],
}
#[derive(Default)]
struct State {
    reasons: BTreeMap<(&'static str, &'static str, Reason), u64>,
    operations: BTreeMap<(&'static str, &'static str), Histogram>,
    inflight: BTreeMap<&'static str, u64>,
    retries: BTreeMap<&'static str, u64>,
    connections: BTreeMap<&'static str, u64>,
}
#[derive(Default)]
pub struct Metrics(Mutex<State>);
pub(super) fn global() -> &'static Metrics {
    static METRICS: OnceLock<Metrics> = OnceLock::new();
    METRICS.get_or_init(Metrics::default)
}
pub fn operation(name: &str) -> &'static str {
    // Callers can define arbitrary operation names. Only this fixed vocabulary becomes labels.
    [
        POLICY,
        PROVIDER_HTTP,
        PROVIDER_PARSE,
        TOOL_VALIDATE,
        SLACK_QUEUE,
        SLACK_STATUS,
        SLACK_WORK,
        REPLY,
        ADMIN,
        RETRY,
        RUN,
        WORKFLOW,
        STEP,
        CHECKPOINT,
        RECONCILIATION,
        APPROVAL,
        DISPATCH,
        MODEL,
        TOOL,
        AGENT,
        SUBWORKFLOW,
        DELEGATION,
        PYTHON,
        MEMORY,
        STARTUP,
        CONFIGURATION,
        HTTP,
        CLI,
        IDENTITY,
        SLACK_ACCEPT,
        SLACK_SOCKET,
        SLACK_AUTH,
        DELIVERY,
        STORAGE_OPEN,
        WORKSPACE,
        SANDBOX,
        STORAGE_READ,
        STORAGE_WRITE,
        SCHEDULER,
    ]
    .into_iter()
    .find(|known| *known == name)
    .unwrap_or("other")
}
pub fn outcome(name: &str) -> &'static str {
    [
        SUCCESS, FAILURE, PAUSED, REJECTED, CANCELLED, QUEUED, FALLBACK,
    ]
    .into_iter()
    .find(|known| *known == name)
    .unwrap_or("other")
}
impl Metrics {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    pub(super) fn started(&self, name: &str) {
        *self.state().inflight.entry(operation(name)).or_default() += 1;
    }
    pub(super) fn completed(&self, signal: &Signal) {
        let mut state = self.state();
        let name = operation(signal.operation);
        let inflight = state.inflight.entry(name).or_default();
        *inflight = inflight.saturating_sub(1);
        if let Some(reason) = signal.reason {
            *state
                .reasons
                .entry((name, outcome(signal.outcome), reason))
                .or_default() += 1;
        }
        let histogram = state
            .operations
            .entry((name, outcome(signal.outcome)))
            .or_default();
        histogram.count += 1;
        histogram.sum += signal.duration_seconds;
        for (index, boundary) in BUCKETS.iter().enumerate() {
            if signal.duration_seconds <= *boundary {
                histogram.buckets[index] += 1;
            }
        }
    }
    /// Prometheus text exposition; only fixed operation and outcome labels are emitted.
    pub fn render(&self) -> String {
        let state = self.state();
        let mut text = String::from(
            "# HELP agent360_operations_total Completed operations by outcome.\n# TYPE agent360_operations_total counter\n\
             # HELP agent360_operation_duration_seconds Operation duration.\n# TYPE agent360_operation_duration_seconds histogram\n\
             # HELP agent360_operations_in_flight Operations currently executing.\n# TYPE agent360_operations_in_flight gauge\n\
             # HELP agent360_retries_total Scheduled retries.\n# TYPE agent360_retries_total counter\n\
             # HELP agent360_connections Active transport connections.\n# TYPE agent360_connections gauge\n",
        );
        text.push_str("# HELP agent360_diagnostics_total Classified outcomes.\n# TYPE agent360_diagnostics_total counter\n");
        for ((operation, outcome, reason), count) in &state.reasons {
            writeln!(text, r#"agent360_diagnostics_total{{operation="{operation}",outcome="{outcome}",reason="{}"}} {count}"#,reason.code()).unwrap();
        }
        for ((operation, outcome), histogram) in &state.operations {
            let labels = format!("operation=\"{operation}\",outcome=\"{outcome}\"");
            writeln!(
                text,
                "agent360_operations_total{{{labels}}} {}",
                histogram.count
            )
            .unwrap();
            for (index, bound) in BUCKETS.iter().enumerate() {
                writeln!(
                    text,
                    "agent360_operation_duration_seconds_bucket{{{labels},le=\"{bound}\"}} {}",
                    histogram.buckets[index]
                )
                .unwrap();
            }
            writeln!(
                text,
                "agent360_operation_duration_seconds_bucket{{{labels},le=\"+Inf\"}} {}",
                histogram.count
            )
            .unwrap();
            writeln!(
                text,
                "agent360_operation_duration_seconds_count{{{labels}}} {}",
                histogram.count
            )
            .unwrap();
            writeln!(
                text,
                "agent360_operation_duration_seconds_sum{{{labels}}} {}",
                histogram.sum
            )
            .unwrap();
        }

        for (metric, values) in [
            ("agent360_operations_in_flight", &state.inflight),
            ("agent360_retries_total", &state.retries),
            ("agent360_connections", &state.connections),
        ] {
            for (operation, value) in values {
                writeln!(text, "{metric}{{operation=\"{operation}\"}} {value}").unwrap();
            }
        }
        text
    }
}
pub fn render() -> String {
    global().render()
}

pub fn retry(name: &'static str) {
    let mut scheduled = Operation::start(RETRY);
    scheduled.outcome(QUEUED);
    *global().state().retries.entry(operation(name)).or_default() += 1;
}
/// Held only while the WebSocket is alive; cancellation also decrements the gauge.
pub struct Connection(&'static str);
impl Connection {
    pub fn opened(name: &'static str) -> Self {
        let name = operation(name);
        *global().state().connections.entry(name).or_default() += 1;
        Self(name)
    }
}
impl Drop for Connection {
    fn drop(&mut self) {
        let mut state = global().state();
        let value = state.connections.entry(self.0).or_default();
        *value = value.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn histogram_counts_failures_and_bounds_untrusted_labels() {
        let metrics = Metrics::default();
        let mut signal = Signal {
            key_step: true,
            reason: None,
            activity: None,
            workspace: None,
            started_ms: 0,
            run_id: None,
            execution_id: None,
            trigger: None,
            link: None,
            context: TraceContext::fresh(),
            parent_span_id: None,
            operation: HTTP,
            outcome: FAILURE,
            duration_seconds: 0.02,
            count_metric: COUNT,
            duration_metric: DURATION,
            count: 1,
        };
        metrics.started(HTTP);
        assert!(
            metrics
                .render()
                .contains("agent360_operations_in_flight{operation=\"agent360.http\"} 1")
        );
        metrics.completed(&signal);
        let text = metrics.render();
        assert!(text.contains(
            "agent360_operations_total{operation=\"agent360.http\",outcome=\"failure\"} 1"
        ));
        assert!(text.contains("le=\"0.005\"} 0"));
        assert!(text.contains("le=\"0.025\"} 1"));
        assert!(text.contains("agent360_operations_in_flight{operation=\"agent360.http\"} 0"));
        signal.operation = POLICY;
        signal.reason = Some(Reason::QualificationMissing);
        signal.outcome = FALLBACK;
        metrics.completed(&signal);
        assert!(metrics.render().contains(r#"agent360_diagnostics_total{operation="agent360.policy",outcome="fallback",reason="qualification_missing"} 1"#));
        signal.operation = "xapp-private-token";
        signal.outcome = "private user input";
        metrics.completed(&signal);
        let text = metrics.render();
        assert!(text.contains("operation=\"other\",outcome=\"other\""));
        assert!(!text.contains("private"));
        assert!(!text.contains(&signal.context.trace_id));
    }
}
