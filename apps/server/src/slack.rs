//! Normalization/delivery boundary. The host verifies Slack signatures and identity.
use agent360_core::{Error, Result, RunStore, telemetry};
use agent360_sdk::{Agent360Harness, ChatSurface, DispatchResult, IncomingEvent, VerifiedCaller};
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
pub struct SlackAdapter {
    pub surface: String,
    pub trigger: String,
}
impl SlackAdapter {
    pub fn handle<S: RunStore>(
        &self,
        app: &Agent360Harness<'_, S>,
        message: SlackMessage,
        verified_caller: &VerifiedCaller,
        trace: Option<&telemetry::TraceContext>,
        delivery: &dyn SlackDelivery,
    ) -> Result<DispatchResult> {
        if app.surface(&self.surface)? != &ChatSurface::Slack {
            return Err(Error("Slack adapter requires a Slack surface".into()));
        }
        if !delivery.accepts(&self.surface, &message.team) {
            return Err(Error("Slack installation is not configured".into()));
        }
        let mapped =
            app.resolve_surface_user(&self.surface, &message.team, &message.external_user)?;
        if mapped.id() != verified_caller.id() {
            return Err(Error("Slack identity differs from verified caller".into()));
        }
        let thread = serde_json::to_string(&(&message.team, &message.channel, &message.thread))
            .map_err(|e| Error(e.to_string()))?;
        let trace = trace.map(telemetry::TraceContext::header);
        let result = app.dispatch(
            IncomingEvent {
                trigger: self.trigger.clone(),
                event_id: message.event_id,
                target: Some(message.agent),
                surface: Some(self.surface.clone()),
                thread: Some(thread),
                conversation: None,
                payload: message.content,
            },
            verified_caller,
            trace.as_deref(),
        )?;
        for reply in &result.messages {
            if reply.author != verified_caller.id() {
                delivery.deliver(&message.channel, &message.thread, &reply.content, &reply.id)?;
            }
        }
        Ok(result)
    }
}
