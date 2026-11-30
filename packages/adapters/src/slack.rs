//! Shared Slack ingress-work and outbound-delivery contracts.
use agent360_core::Result;
use serde_json::Value;
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SlackMessage {
    pub event_id: String,
    pub team: String,
    pub external_user: String,
    pub channel: String,
    pub thread: String,
    pub agent: String,
    pub content: Value,
}
/// Implement with idempotent delivery keyed by message ID (or a durable outbox).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct SlackWork {
    pub run_id: String,
    pub surface: String,
    pub trigger: String,
    pub message: SlackMessage,
}

pub trait SlackDelivery: Send + Sync {
    /// Optional live progress for a single accepted message. Never contains reasoning/payloads.
    fn progress_sink(
        &self,
        _message: &SlackMessage,
    ) -> Option<std::sync::Arc<dyn agent360_core::ProgressSink>> {
        None
    }
    fn finish_progress(
        &self,
        _message: &SlackMessage,
        _status: agent360_core::RunStatus,
    ) -> Result<()> {
        Ok(())
    }
    fn deliver_reply(
        &self,
        message: &SlackMessage,
        content: &Value,
        idempotency_key: &str,
    ) -> Result<()> {
        self.deliver(&message.channel, &message.thread, content, idempotency_key)
    }

    fn validate_connection(&self) -> Result<()> {
        Ok(())
    }
    fn accepts(&self, _surface: &str, _team: &str) -> bool {
        true
    }
    fn claim_event(&self, _message: &SlackMessage) -> Result<()> {
        Ok(())
    }
    fn owns_run(&self, _run_id: &str) -> Result<bool> {
        Ok(true)
    }
    fn request_approval(&self, _message: &SlackMessage, _run_id: &str, _step: &str) -> Result<()> {
        Ok(())
    }
    /// Return true when this delivery implementation owns execution recovery.
    fn record_work(&self, _work: SlackWork) -> Result<bool> {
        Ok(false)
    }
    fn pending_work(&self) -> Result<Vec<SlackWork>> {
        Ok(vec![])
    }
    fn finish_work(&self, _run_id: &str) -> Result<()> {
        Ok(())
    }

    fn deliver(
        &self,
        channel: &str,
        thread: &str,
        content: &Value,
        idempotency_key: &str,
    ) -> Result<()>;
}
