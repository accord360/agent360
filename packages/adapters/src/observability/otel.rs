//! Opt-in OTLP/HTTP export and bounded, in-process Studio retention.
use agent360_core::{
    Error, Result,
    telemetry::{
        Signal, TelemetrySink, TraceContext,
        vocabulary::{attribute, event, label, metric, unit},
    },
};
use opentelemetry::{
    Context, KeyValue,
    logs::{LogRecord, Logger, LoggerProvider, Severity},
    metrics::{Counter, Histogram, MeterProvider},
    trace::{
        Link, Span, SpanContext, SpanId, Status, TraceContextExt, TraceFlags, TraceId, TraceState,
        Tracer, TracerProvider,
    },
};
use opentelemetry_sdk::{
    Resource,
    logs::{SdkLogger, SdkLoggerProvider},
    metrics::SdkMeterProvider,
    trace::{SdkTracer, SdkTracerProvider},
};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, UNIX_EPOCH},
};

struct Export {
    logger: SdkLogger,
    tracer: SdkTracer,
    count: Counter<u64>,
    duration: Histogram<f64>,
    starts: Counter<u64>,
}
trait Measures: Send + Sync {
    fn measure(&self, s: &Signal);
}
struct Bridge {
    export: Option<Arc<dyn Measures>>,
    queue: Option<std::sync::mpsc::SyncSender<Signal>>,
    dropped: std::sync::atomic::AtomicU64,
    policy: super::Observability,
    capacity: usize,
    signals: Mutex<VecDeque<Signal>>,
}

static ACTIVE: std::sync::RwLock<Option<Arc<Bridge>>> = std::sync::RwLock::new(None);
fn active() -> Option<Arc<Bridge>> {
    ACTIVE.try_read().ok()?.clone()
}

struct Dispatch;
impl TelemetrySink for Dispatch {
    fn record(&self, s: Signal) {
        if let Some(active) = active() {
            active.record(s);
        }
    }
}
type Providers = (SdkTracerProvider, SdkLoggerProvider, SdkMeterProvider);
/// Dropping the lease disconnects its queue before waiting on bounded drain.
#[must_use]
pub struct TelemetryGuard {
    lease: Option<Arc<Bridge>>,
    stopped: Option<std::sync::mpsc::Receiver<()>>,
    limit: Duration,
}
impl TelemetryGuard {
    pub(crate) fn disabled() -> Self {
        Self {
            lease: None,
            stopped: None,
            limit: Duration::ZERO,
        }
    }
    pub fn lost(&self) -> u64 {
        self.lease
            .as_ref()
            .map_or(0, |s| s.dropped.load(std::sync::atomic::Ordering::Relaxed))
    }
}
impl Drop for TelemetryGuard {
    fn drop(&mut self) {
        if let Some(lease) = self.lease.take() {
            if let Ok(mut active) = ACTIVE.write()
                && active.as_ref().is_some_and(|b| Arc::ptr_eq(&lease, b))
            {
                active.take();
            }
            if lease.dropped.load(std::sync::atomic::Ordering::Relaxed) > 0 {
                tracing::warn!(target:"agent360","telemetry queue shed events");
            }
            drop(lease);
        }
        if let Some(stopped) = self.stopped.take()
            && stopped.recv_timeout(self.limit).is_err()
        {
            tracing::warn!(target:"agent360","telemetry flush incomplete")
        }
    }
}
fn unavailable(_: impl std::fmt::Display) -> Error {
    Error("invalid OTLP exporter configuration".into())
}
/// Legacy executable entry point.
pub fn start_telemetry() -> Result<TelemetryGuard> {
    start(
        super::Observability::new()
            .enabled(true)
            .logs(super::SafeText)
            .traces(super::Sample::Ratio(1.0))
            .metrics(super::Bounded)
            .export_if_bound("private-otlp"),
    )
}

fn export_enabled(policy: super::Observability) -> Result<bool> {
    if policy.exporter.is_none() {
        return Ok(false);
    }
    if super::victoria::enabled() {
        return Ok(true);
    }
    let Some(raw) = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT")
        .ok()
        .filter(|s| !s.trim().is_empty())
    else {
        return Ok(false);
    };
    let url = reqwest::Url::parse(&raw).map_err(unavailable)?;
    if !matches!(url.scheme(), "http" | "https")
        || !matches!(url.host_str(), Some("127.0.0.1" | "[::1]"))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || ["TRACES", "METRICS", "LOGS"]
            .iter()
            .any(|s| std::env::var_os(format!("OTEL_EXPORTER_OTLP_{s}_ENDPOINT")).is_some())
    {
        return Err(unavailable("endpoint"));
    }
    Ok(true)
}
pub(super) fn start(policy: super::Observability) -> Result<TelemetryGuard> {
    let capacity = std::env::var("AGENT360_TRACE_CAPACITY")
        .ok()
        .map(|s| s.parse::<usize>())
        .transpose()
        .map_err(unavailable)?
        .unwrap_or(0);
    if capacity > 100_000 {
        return Err(Error("AGENT360_TRACE_CAPACITY must be 0..100000".into()));
    }
    let mut providers: Option<Providers> = None;
    let export = if export_enabled(policy)? {
        use opentelemetry_otlp::WithHttpConfig;
        let headers = super::victoria::headers()?;
        let resource = Resource::builder().build();
        let spans = opentelemetry_otlp::SpanExporter::builder()
            .with_http()
            .with_headers(headers.clone())
            .build()
            .map_err(unavailable)?;
        let records = opentelemetry_otlp::LogExporter::builder()
            .with_http()
            .with_headers(headers.clone())
            .build()
            .map_err(unavailable)?;
        let measures = opentelemetry_otlp::MetricExporter::builder()
            .with_http()
            .with_headers(headers.clone())
            .build()
            .map_err(unavailable)?;
        let traces = SdkTracerProvider::builder()
            .with_resource(resource.clone())
            .with_batch_exporter(spans)
            .build();
        let logs = SdkLoggerProvider::builder()
            .with_resource(resource.clone())
            .with_batch_exporter(records)
            .build();
        let metrics = SdkMeterProvider::builder()
            .with_resource(resource)
            .with_periodic_exporter(measures)
            .build();
        let meter = metrics.meter("agent360");
        let e = Export {
            logger: logs.logger("agent360"),
            tracer: traces.tracer("agent360"),
            count: meter
                .u64_counter(metric::COUNT)
                .with_unit(unit::COUNT)
                .build(),
            starts: meter
                .u64_counter(metric::STARTS)
                .with_unit(unit::COUNT)
                .build(),
            duration: meter
                .f64_histogram(metric::DURATION)
                .with_unit(unit::SECONDS)
                .build(),
        };
        providers = Some((traces, logs, metrics));
        Some(Arc::new(e))
    } else {
        None
    };

    let worker = export.clone().map(|e| {
        move |rx: std::sync::mpsc::Receiver<Signal>| {
            for s in rx {
                e.emit(&s, policy);
            }
            if let Some((traces, logs, metrics)) = providers {
                for status in [traces.shutdown(), logs.shutdown(), metrics.shutdown()] {
                    if status.is_err() {
                        tracing::warn!(target:"agent360","telemetry flush incomplete")
                    }
                }
            }
        }
    });
    lease(
        policy,
        capacity,
        export.map(|m| m as Arc<dyn Measures>),
        worker,
    )
}
fn lease(
    policy: super::Observability,
    capacity: usize,
    export: Option<Arc<dyn Measures>>,
    worker: Option<impl FnOnce(std::sync::mpsc::Receiver<Signal>) + Send + 'static>,
) -> Result<TelemetryGuard> {
    static INSTALLED: OnceLock<bool> = OnceLock::new();
    let mut gate = ACTIVE.write().map_err(unavailable)?;
    if gate.is_some()
        || !*INSTALLED
            .get_or_init(|| agent360_core::telemetry::install_host(Arc::new(Dispatch)).is_ok())
    {
        return Err(Error("telemetry already initialized".into()));
    }
    let mut guard = TelemetryGuard::disabled();
    let queue = if let Some(worker) = worker {
        let (tx, rx) = std::sync::mpsc::sync_channel(policy.queue_capacity);
        let (done, stopped) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("agent360-telemetry".into())
            .spawn(move || {
                worker(rx);
                let _ = done.send(());
            })
            .map_err(unavailable)?;
        guard.stopped = Some(stopped);
        guard.limit = Duration::from_millis(policy.flush_timeout_ms);
        Some(tx)
    } else {
        None
    };
    let bridge = Arc::new(Bridge {
        capacity,
        policy,
        export,
        queue,
        dropped: Default::default(),
        signals: Mutex::default(),
    });
    *gate = Some(bridge.clone());
    guard.lease = Some(bridge);
    Ok(guard)
}
pub(crate) fn recent(trace_id: &str) -> Vec<Signal> {
    let Some(b) = active() else { return vec![] };
    let Ok(signals) = b.signals.lock() else {
        return vec![];
    };
    signals
        .iter()
        .filter(|s| s.context.trace_id == trace_id)
        .cloned()
        .collect()
}
/// One bounded pass for an authorized page. Prefer the most specific diagnostic.
pub(crate) fn diagnostics(rows: &mut [serde_json::Value]) {
    use agent360_core::telemetry as t;
    let Some(bridge) = active() else { return };
    let Ok(signals) = bridge.signals.lock() else {
        return;
    };
    let mut issues = std::collections::HashMap::new();
    for s in signals.iter() {
        let Some(reason) = s.reason else { continue };
        let rank = match (s.operation, s.outcome) {
            (t::PROVIDER_PARSE, _) => 5,
            (t::PROVIDER_HTTP, _) => 4,
            (t::TOOL | t::TOOL_VALIDATE | t::DELIVERY | t::REPLY | t::MODEL, _) => 3,
            (_, t::FALLBACK) => 2,
            _ => continue,
        };
        let entry = issues
            .entry(s.context.trace_id.as_str())
            .or_insert((rank, s, reason));
        if entry.0 <= rank {
            *entry = (rank, s, reason);
        }
    }
    for row in rows {
        if let Some((_, s, reason)) = row["trace_id"].as_str().and_then(|id| issues.get(id)) {
            row["diagnostic"] = serde_json::json!({"operation":s.operation,"reason":reason,"outcome":s.outcome,"span":s.context.span_id});
        }
    }
}
impl TelemetrySink for Bridge {
    fn record(&self, mut s: Signal) {
        s.run_id = s
            .run_id
            .filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()));
        s.execution_id = s
            .execution_id
            .filter(|id| id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()));
        if self.policy.metrics
            && let Some(export) = &self.export
        {
            export.measure(&s);
        }
        let sampled = s.context.sampled && self.policy.sampled(&s.context.trace_id);
        if (sampled || self.policy.logs.is_some())
            && let Some(queue) = &self.queue
            && queue.try_send(s.clone()).is_err()
        {
            self.dropped
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        if sampled
            && self.capacity > 0
            && let Ok(mut signals) = self.signals.try_lock()
        {
            if signals.len() == self.capacity {
                signals.pop_front();
            }

            signals.push_back(s)
        }
    }
}
fn context(t: &TraceContext, span: &str) -> Option<SpanContext> {
    Some(SpanContext::new(
        TraceId::from_hex(&t.trace_id).ok()?,
        SpanId::from_hex(span).ok()?,
        if t.sampled {
            TraceFlags::SAMPLED
        } else {
            TraceFlags::default()
        },
        true,
        TraceState::default(),
    ))
}
impl Export {
    fn labels(s: &Signal) -> Vec<KeyValue> {
        let mut labels = vec![
            KeyValue::new(label::OPERATION, s.operation),
            KeyValue::new(label::OUTCOME, s.outcome),
        ];
        if let Some(kind) = s.trigger {
            labels.push(KeyValue::new(label::TRIGGER_KIND, kind))
        }
        labels
    }
}
impl Measures for Export {
    fn measure(&self, s: &Signal) {
        let labels = Self::labels(s);
        self.count.add(1, &labels);
        self.duration.record(s.duration_seconds, &labels);
        if s.trigger.is_some() && s.parent_span_id.is_none() {
            self.starts.add(1, &labels)
        }
    }
}
impl Export {
    fn emit(&self, s: &Signal, policy: super::Observability) {
        let Some(sc) = context(&s.context, &s.context.span_id) else {
            return;
        };
        let mut labels = Self::labels(s);
        labels.push(KeyValue::new(attribute::KEY_STEP, s.key_step));
        let start = UNIX_EPOCH + Duration::from_millis(s.started_ms);
        let end = start + Duration::from_secs_f64(s.duration_seconds);
        let record = s.application_log();
        let mut log = self.logger.create_log_record();
        if let Some(record) = record {
            log.set_timestamp(end);
            log.set_event_name(event::APPLICATION);
            log.set_trace_context(sc.trace_id(), sc.span_id(), Some(sc.trace_flags()));
            log.set_severity_text(record.severity);
            log.set_severity_number(match record.severity {
                "ERROR" => Severity::Error,
                "WARN" => Severity::Warn,
                _ => Severity::Info,
            });
            log.set_body(record.message.into());
            log.add_attribute(attribute::LOG_VERSION, "1");
        }
        log.add_attribute(label::OPERATION, s.operation);
        log.add_attribute(label::OUTCOME, s.outcome);
        log.add_attribute(attribute::DURATION_SECONDS, s.duration_seconds);
        if let Some(kind) = s.trigger {
            log.add_attribute(attribute::TRIGGER_KIND, kind)
        }
        if let Some(w) = &s.workspace {
            for (k, v) in [
                ("agent360.lease", w.lease.clone()),
                ("agent360.job", w.operation.clone()),
                ("agent360.consumer", w.consumer.clone()),
                ("agent360.adapter", w.adapter.to_owned()),
                ("agent360.bytes", w.bytes.to_string()),
                ("agent360.cleanup", w.cleanup.to_owned()),
            ] {
                labels.push(KeyValue::new(k, v.clone()));
                log.add_attribute(k, v);
            }
        }
        if let Some(reason) = s.reason {
            labels.push(KeyValue::new(attribute::REASON, reason.code()));
            log.add_attribute(attribute::REASON, reason.code());
        }
        if let Some(id) = s
            .run_id
            .as_ref()
            .filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            labels.push(KeyValue::new(attribute::RUN_ID, id.clone()));
            log.add_attribute(attribute::RUN_ID, id.clone());
        }
        if let Some(id) = s
            .execution_id
            .as_ref()
            .filter(|id| id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            labels.push(KeyValue::new(attribute::EXECUTION_ID, id.clone()));
            log.add_attribute(attribute::EXECUTION_ID, id.clone());
        }
        if let Some(a) = &s.activity {
            for (key, value) in [
                (attribute::TARGET, a.target.clone()),
                (attribute::TURN, a.turn.map(|n| n.to_string())),
                (attribute::ATTEMPT, a.attempt.map(|n| n.to_string())),
                (attribute::CALL, a.call.map(|n| n.to_string())),
                (attribute::TOOL_NAME, a.tool.clone()),
                (attribute::QUESTION_REF, a.question_ref.clone()),
                (attribute::REPLY_REF, a.reply_ref.clone()),
            ] {
                if let Some(value) = value {
                    labels.push(KeyValue::new(key, value.clone()));
                    log.add_attribute(key, value);
                }
            }
        }
        if policy.logs.is_some() && record.is_some() {
            self.logger.emit(log);
        }
        if !s.context.sampled || !policy.sampled(&s.context.trace_id) {
            return;
        }
        let parent = s
            .parent_span_id
            .as_ref()
            .and_then(|id| context(&s.context, id))
            .map(|p| Context::new().with_remote_span_context(p))
            .unwrap_or_default();
        let mut builder = self
            .tracer
            .span_builder(
                match s
                    .activity
                    .as_ref()
                    .and_then(|a| a.target.as_deref().or(a.tool.as_deref()))
                {
                    Some(target) => format!("{} · {}", s.operation, target),
                    None => s.operation.to_owned(),
                },
            )
            .with_trace_id(sc.trace_id())
            .with_span_id(sc.span_id())
            .with_start_time(start)
            .with_attributes(labels);
        if let Some(link) = s.link.as_ref().and_then(|t| context(t, &t.span_id)) {
            builder = builder.with_links(vec![Link::new(link, vec![], 0)])
        }
        if s.outcome == "failure" {
            builder = builder.with_status(Status::error("operation failed"))
        }
        let mut span = builder.start_with_context(&self.tracer, &parent);
        if let Some(reason) = s.reason {
            span.add_event_with_timestamp(
                event::DIAGNOSTIC,
                end,
                vec![KeyValue::new(attribute::REASON, reason.code())],
            );
        }
        span.end_with_timestamp(end);
    }
}

#[cfg(test)]
mod retention_tests {
    use super::*;
    use agent360_core::telemetry::{COUNT, DURATION, STEP, SUCCESS};

    #[test]
    fn bounded_retention_evicts_oldest_and_zero_disables_recording() {
        for capacity in [0, 2] {
            let bridge = Bridge {
                export: None,
                queue: None,
                dropped: Default::default(),
                policy: super::super::Observability::new().traces(super::super::Sample::Ratio(1.0)),
                capacity,
                signals: Mutex::default(),
            };
            for started_ms in 0..5 {
                bridge.record(Signal {
                    key_step: true,
                    activity: None,
                    workspace: None,
                    reason: None,
                    started_ms,
                    run_id: None,
                    execution_id: None,
                    trigger: None,
                    link: None,
                    context: TraceContext::fresh(),
                    parent_span_id: None,
                    operation: STEP,
                    outcome: SUCCESS,
                    duration_seconds: 0.01,
                    count_metric: COUNT,
                    duration_metric: DURATION,
                    count: 1,
                });
            }
            let retained = bridge.signals.lock().unwrap();
            assert_eq!(retained.len(), capacity);
            if capacity > 0 {
                assert_eq!(retained[0].started_ms, 3);
                assert_eq!(retained[1].started_ms, 4);
            }
        }
    }
}
#[cfg(test)]
mod policy_tests {
    use super::*;
    use crate::observability::{Bounded, Observability, SafeJson, Sample};
    use agent360_core::telemetry as t;
    use std::{sync::mpsc, time::Instant};
    #[derive(Default)]
    struct Recording(Mutex<Vec<Signal>>);
    impl Measures for Recording {
        fn measure(&self, s: &Signal) {
            self.0.lock().unwrap().push(s.clone());
        }
    }
    #[test]
    fn unsafe_settings_are_rejected_and_messages_have_no_secrets() {
        let p = Observability::new();
        for bad in [
            p.traces(Sample::Ratio(f64::NAN)),
            p.traces(Sample::Ratio(-1.)),
            p.traces(Sample::Ratio(1.1)),
            p.queue_capacity(0),
            p.flush_timeout_ms(10001),
            p.export_if_bound("private-value"),
        ] {
            assert!(
                !bad.validate()
                    .unwrap_err()
                    .to_string()
                    .contains("private-value")
            );
        }
        let half = p.traces(Sample::Ratio(0.5));
        assert!(half.sampled("00000000"));
        assert!(!half.sampled("ffffffff"));
        assert!(p.start(true).unwrap().lease.is_none());
    }
    #[test]
    fn recording_exporter_tracks_attempts_counts_and_deadline_without_payloads() {
        let p = Observability::new()
            .enabled(true)
            .logs(SafeJson)
            .metrics(Bounded)
            .queue_capacity(4096);
        for sampled in [0., 1.] {
            let policy = p.traces(Sample::Ratio(sampled));
            let recorder = Arc::new(Recording::default());
            let (tx, rx) = mpsc::channel();
            let guard = lease(
                policy,
                4096,
                Some(recorder.clone()),
                Some(move |input: mpsc::Receiver<Signal>| {
                    for s in input {
                        tx.send(s).unwrap();
                    }
                }),
            )
            .unwrap();
            assert!(policy.start(true).is_err());
            let root = t::TraceContext::fresh();
            {
                let mut agent = t::Operation::dispatch(
                    root.clone(),
                    "private-value".into(),
                    "user_message",
                    None,
                    false,
                );
                let mut turn = agent.child(t::AGENT);
                let mut flow = turn.child(t::WORKFLOW);
                flow.child(t::TOOL).success();
                flow.child(t::RETRY).success();
                let mut resumed = t::Operation::continue_from(t::WORKFLOW, &flow.context());
                resumed.success();
                flow.success();
                turn.success();
                agent.success();
            }
            let own = |s: &Signal| s.context.trace_id == root.trace_id;
            let spans = recent(&root.trace_id);
            assert_eq!(spans.len(), if sampled == 1. { 6 } else { 0 });
            drop(guard);
            let logged = rx.try_iter().filter(own).collect::<Vec<_>>();
            assert_eq!(logged.len(), 6);
            assert!(logged.iter().all(|s| s.run_id.is_none()));
            let metrics = recorder.0.lock().unwrap();
            let own = metrics.iter().filter(|s| own(s)).collect::<Vec<_>>();
            assert_eq!(own.len(), 6);
            assert!(
                own.iter()
                    .all(|s| s.duration_seconds >= 0. && Export::labels(s).len() <= 3)
            );
            let workflows = own
                .iter()
                .filter(|s| s.operation == t::WORKFLOW)
                .collect::<Vec<_>>();
            assert_eq!(workflows.len(), 2);
            assert_ne!(workflows[0].context.span_id, workflows[1].context.span_id);
            assert_eq!(
                workflows[0].parent_span_id.as_ref(),
                Some(&workflows[1].context.span_id)
            );
        }
        let (unblock, wait) = mpsc::channel();
        let guard = lease(
            p.queue_capacity(1).flush_timeout_ms(20),
            0,
            None,
            Some(move |rx: mpsc::Receiver<Signal>| {
                let _ = wait.recv();
                drop(rx);
            }),
        )
        .unwrap();
        for _ in 0..20 {
            t::Operation::start(t::STEP).success();
        }
        assert!(guard.lost() >= 19);
        let started = Instant::now();
        drop(guard);
        assert!(started.elapsed() < Duration::from_secs(1));
        unblock.send(()).unwrap();
        assert!(active().is_none());
    }
}
