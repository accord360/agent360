use agent360_sdk::{
    Observability,
    observability::{Bounded, Redaction, SafeJson, Sample},
};

/// Export only to an explicitly configured deployment binding.
#[agent360_sdk::observability(name = "gtm-signals")]
pub(crate) fn gtm_signals() -> Observability {
    Observability::new()
        .enabled(true)
        .logs(SafeJson)
        .traces(Sample::Ratio(1.0))
        .metrics(Bounded)
        .redact(Redaction::Strict)
        .export_if_bound("private-otlp")
        .queue_capacity(1024)
        .flush_timeout_ms(1500)
}
