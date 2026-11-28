//! Normalization/delivery boundary. The host verifies Slack signatures and identity.
pub use crate::slack::{SlackDelivery, SlackMessage, SlackWork};
use agent360_application::{
    Application, ChatSurface, DispatchResult, IncomingEvent, VerifiedCaller,
};
use agent360_core::{Error, Result, RunStore, telemetry};
pub struct SlackAdapter {
    pub surface: String,
    pub trigger: String,
}
impl SlackAdapter {
    pub fn handle<S: RunStore>(
        &self,
        app: &Application<'_, S>,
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
