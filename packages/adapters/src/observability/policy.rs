//! Portable, bounded signal policy. Endpoints and credentials belong to deployment.
use agent360_core::{Error, Result};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
pub enum Sample {
    Ratio(f64),
}
#[derive(Clone, Copy, Debug, Serialize)]
pub enum Redaction {
    Strict,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub enum Logs {
    SafeJson,
    SafeText,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Bounded;
pub use Logs::{SafeJson, SafeText};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Observability {
    pub(super) enabled: bool,
    pub(super) logs: Option<Logs>,
    pub(super) traces: Sample,
    pub(super) metrics: bool,
    redaction: Redaction,
    pub(super) exporter: Option<&'static str>,
    pub(super) queue_capacity: usize,
    pub(super) flush_timeout_ms: u64,
}
impl Default for Observability {
    fn default() -> Self {
        Self::new()
    }
}
impl Observability {
    pub const fn new() -> Self {
        Self {
            enabled: false,
            logs: None,
            traces: Sample::Ratio(0.),
            metrics: false,
            redaction: Redaction::Strict,
            exporter: None,
            queue_capacity: 1024,
            flush_timeout_ms: 1500,
        }
    }
    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = v;
        self
    }
    pub fn logs(mut self, v: Logs) -> Self {
        self.logs = Some(v);
        self
    }
    pub fn metrics(mut self, _: Bounded) -> Self {
        self.metrics = true;
        self
    }
    pub fn traces(mut self, v: Sample) -> Self {
        self.traces = v;
        self
    }
    pub fn redact(mut self, v: Redaction) -> Self {
        self.redaction = v;
        self
    }
    pub fn export_if_bound(mut self, v: &'static str) -> Self {
        self.exporter = Some(v);
        self
    }
    pub fn queue_capacity(mut self, n: usize) -> Self {
        self.queue_capacity = n;
        self
    }
    pub fn flush_timeout_ms(mut self, n: u64) -> Self {
        self.flush_timeout_ms = n;
        self
    }
    pub fn validate(&self) -> Result<()> {
        let Sample::Ratio(ratio) = self.traces;
        if !(0.0..=1.0).contains(&ratio)
            || !(1..=16384).contains(&self.queue_capacity)
            || !(1..=10000).contains(&self.flush_timeout_ms)
            || !matches!(self.exporter, None | Some("private-otlp"))
        {
            return Err(Error(
                "invalid observability sampling, queue, flush deadline or exporter reference"
                    .into(),
            ));
        }
        Ok(())
    }
    pub(super) fn sampled(&self, id: &str) -> bool {
        let Sample::Ratio(p) = self.traces;
        p > 0.0
            && (p == 1.0
                || id
                    .get(..8)
                    .and_then(|prefix| u32::from_str_radix(prefix, 16).ok())
                    .is_some_and(|n| (n as f64) < p * 4294967296.0))
    }

    pub fn start(self, host_subscriber: bool) -> Result<super::TelemetryGuard> {
        self.validate()?;
        let enabled =
            self.enabled && std::env::var("AGENT360_OBSERVABILITY").as_deref() != Ok("off");
        if !enabled {
            return Ok(super::TelemetryGuard::disabled());
        }
        let guard = super::otel::start(self)?;
        if !host_subscriber && let Some(format) = self.logs {
            super::init(
                match format {
                    SafeJson => "json",
                    SafeText => "text",
                },
                true,
            )?;
        }
        Ok(guard)
    }
}
