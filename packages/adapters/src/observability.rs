//! Optional local logging for executable hosts; libraries never install a subscriber implicitly.
use agent360_core::{Error, Result};
use tracing_subscriber::{
    filter::{LevelFilter, Targets},
    prelude::*,
};

/// Preserve safe correlation metadata when moving synchronous work off the async executor.
pub(crate) fn spawn_blocking<F, R>(work: F) -> tokio::task::JoinHandle<R>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    let context = agent360_core::telemetry::current_context();
    let span = tracing::Span::current();
    let dispatcher = tracing::dispatcher::get_default(Clone::clone);
    tokio::task::spawn_blocking(move || {
        let _context = context
            .as_ref()
            .map(agent360_core::telemetry::TraceContext::enter);
        tracing::dispatcher::with_default(&dispatcher, || span.in_scope(work))
    })
}

/// Install once in main, before launching. No remote exporter or file output is configured.
pub fn init_from_env() -> Result<()> {
    init("text", false)
}
fn init(default_format: &str, preserve_existing: bool) -> Result<()> {
    let level = std::env::var("AGENT360_LOG_LEVEL").unwrap_or_else(|_| "info".into());
    let level = match level.as_str() {
        "off" => LevelFilter::OFF,
        "error" => LevelFilter::ERROR,
        "warn" => LevelFilter::WARN,
        "info" => LevelFilter::INFO,
        "debug" => LevelFilter::DEBUG,
        "trace" => LevelFilter::TRACE,
        _ => {
            return Err(Error(
                "AGENT360_LOG_LEVEL must be off, error, warn, info, debug or trace".into(),
            ));
        }
    };
    // Third-party HTTP/TLS libraries are excluded even at trace level.
    let filter = Targets::new().with_target("agent360", level);
    let format = std::env::var("AGENT360_LOG_FORMAT").unwrap_or_else(|_| default_format.into());
    let result = match format.as_str() {
        "text" => tracing_subscriber::registry()
            .with(
                tracing_subscriber::fmt::layer()
                    .with_ansi(false)
                    .with_writer(std::io::stderr)
                    .with_filter(filter),
            )
            .try_init(),
        "json" => tracing_subscriber::registry()
            .with(
                tracing_subscriber::fmt::layer()
                    .json()
                    .with_writer(std::io::stderr)
                    .with_filter(filter),
            )
            .try_init(),
        _ => return Err(Error("AGENT360_LOG_FORMAT must be text or json".into())),
    };
    if preserve_existing && tracing::dispatcher::has_been_set() {
        return Ok(());
    }
    result.map_err(|_| {
        Error("a tracing subscriber is already installed; initialize logging only once".into())
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use agent360_core::telemetry;
    use std::{
        io::Write,
        sync::{Arc, Mutex},
    };

    #[derive(Clone, Default)]
    pub(crate) struct LogBuffer(Arc<Mutex<Vec<u8>>>);
    impl LogBuffer {
        pub(crate) fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }
    impl Write for LogBuffer {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for LogBuffer {
        type Writer = Self;
        fn make_writer(&'a self) -> Self {
            self.clone()
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn correlation_survives_yields_and_blocking_workers_without_logging_payloads() {
        use tracing::instrument::WithSubscriber;
        let output = LogBuffer::default();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_writer(output.clone())
            .finish();
        let dispatcher = tracing::Dispatch::new(subscriber);
        let operation = tracing::dispatcher::with_default(&dispatcher, || {
            telemetry::Operation::start(telemetry::HTTP)
        });
        let expected = operation.context();
        operation
            .in_context(async {
                tokio::task::yield_now().await;
                assert_eq!(telemetry::current_context(), Some(expected.clone()));
                let expected = expected.clone();
                spawn_blocking(move || {
                    let child = telemetry::Operation::start(telemetry::STORAGE_READ);
                    assert_eq!(child.context().trace_id, expected.trace_id);
                    assert_ne!(child.context().span_id, expected.span_id);
                    telemetry::observe(telemetry::IDENTITY, || {
                        Err::<(), _>(Error("xapp-private-error-body".into()))
                    })
                    .unwrap_err();
                })
                .await
                .unwrap();
            })
            .with_subscriber(dispatcher)
            .await;
        assert!(telemetry::current_context().is_none());
        let text = output.text();
        assert!(text.contains("Identity check failed"));
        assert!(text.contains(&expected.trace_id));
        assert!(!text.contains("xapp-private-error-body"));
        for line in text.lines() {
            let _: serde_json::Value = serde_json::from_str(line).unwrap();
        }
    }
}

mod policy;
pub use policy::*;
mod otel;
pub(crate) mod victoria;
pub use otel::{TelemetryGuard, start_telemetry};
pub(crate) use otel::{diagnostics, recent};
