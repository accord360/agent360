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
struct Bridge {
    export: Option<Export>,
    capacity: usize,
    signals: Mutex<VecDeque<Signal>>,
}
static BRIDGE: OnceLock<Arc<Bridge>> = OnceLock::new();

/// Hold this guard until all workers have stopped so batch exporters flush.
#[must_use]
pub struct TelemetryGuard(Option<(SdkTracerProvider, SdkLoggerProvider, SdkMeterProvider)>);
impl Drop for TelemetryGuard {
    fn drop(&mut self) {
        if let Some((traces, logs, metrics)) = self.0.take() {
            for status in [traces.shutdown(), logs.shutdown(), metrics.shutdown()] {
                if status.is_err() {
                    tracing::warn!(target:"agent360","telemetry flush incomplete")
                }
            }
        }
    }
}
fn unavailable(_: impl std::fmt::Display) -> Error {
    Error("invalid OTLP exporter configuration".into())
}
pub fn start_telemetry() -> Result<TelemetryGuard> {
    let capacity = std::env::var("AGENT360_TRACE_CAPACITY")
        .ok()
        .map(|s| s.parse::<usize>())
        .transpose()
        .map_err(unavailable)?
        .unwrap_or(0);
    if capacity > 100_000 {
        return Err(Error("AGENT360_TRACE_CAPACITY must be 0..100000".into()));
    }
    let mut guard = TelemetryGuard(None);
    let export = if super::victoria::enabled()
        || std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT").is_ok_and(|s| !s.trim().is_empty())
    {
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
        guard.0 = Some((traces, logs, metrics));
        Some(e)
    } else {
        None
    };
    if capacity > 0 || export.is_some() {
        tracing::info!(target:"agent360",capacity,otlp=export.is_some(),"trace recording configured");
        let bridge = Arc::new(Bridge {
            capacity,
            export,
            signals: Mutex::new(VecDeque::new()),
        });
        agent360_core::telemetry::install_host(bridge.clone())
            .map_err(|_| Error("telemetry sink already registered".into()))?;
        BRIDGE
            .set(bridge)
            .map_err(|_| Error("telemetry already initialized".into()))?;
    }
    Ok(guard)
}

pub(crate) fn recent(trace_id: &str) -> Vec<Signal> {
    let Some(b) = BRIDGE.get() else { return vec![] };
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
    let Some(bridge) = BRIDGE.get() else { return };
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
    fn record(&self, s: Signal) {
        if let Some(export) = &self.export {
            export.record(&s)
        }
        if self.capacity > 0
            && let Ok(mut signals) = self.signals.lock()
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
    fn record(&self, s: &Signal) {
        let Some(sc) = context(&s.context, &s.context.span_id) else {
            return;
        };
        let mut labels = vec![
            KeyValue::new(label::OPERATION, s.operation),
            KeyValue::new(label::OUTCOME, s.outcome),
        ];
        if let Some(kind) = s.trigger {
            labels.push(KeyValue::new(label::TRIGGER_KIND, kind))
        }
        self.count.add(1, &labels);
        self.duration.record(s.duration_seconds, &labels);
        if s.trigger.is_some() && s.parent_span_id.is_none() {
            self.starts.add(1, &labels)
        }
        let mut log = self.logger.create_log_record();
        log.set_event_name(event::COMPLETED);
        log.set_trace_context(sc.trace_id(), sc.span_id(), Some(sc.trace_flags()));
        log.set_severity_number(if s.outcome == "failure" {
            Severity::Error
        } else {
            Severity::Info
        });
        log.set_body(s.operation.into());
        log.add_attribute(label::OPERATION, s.operation);
        log.add_attribute(label::OUTCOME, s.outcome);
        log.add_attribute(attribute::DURATION_SECONDS, s.duration_seconds);
        if let Some(kind) = s.trigger {
            log.add_attribute(attribute::TRIGGER_KIND, kind)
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
        self.logger.emit(log);
        let parent = s
            .parent_span_id
            .as_ref()
            .and_then(|id| context(&s.context, id))
            .map(|p| Context::new().with_remote_span_context(p))
            .unwrap_or_default();
        let start = UNIX_EPOCH + Duration::from_millis(s.started_ms);
        let mut builder = self
            .tracer
            .span_builder(s.operation)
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
        span.end_with_timestamp(start + Duration::from_secs_f64(s.duration_seconds));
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
                capacity,
                signals: Mutex::default(),
            };
            for started_ms in 0..5 {
                bridge.record(Signal {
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
