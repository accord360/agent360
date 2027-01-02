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
        let incoming = IncomingEvent {
            trigger: self.trigger.clone(),
            event_id: message.event_id.clone(),
            target: Some(message.agent.clone()),
            surface: Some(self.surface.clone()),
            thread: Some(thread),
            conversation: None,
            payload: message.content.clone(),
        };
        let result = match delivery.progress_sink(&message) {
            Some(progress) => {
                app.dispatch_with_progress(incoming, verified_caller, trace.as_deref(), progress)
            }
            None => app.dispatch(incoming, verified_caller, trace.as_deref()),
        };
        let result = match result {
            Ok(result) => result,
            Err(error) => {
                let _ = delivery.finish_progress(&message, agent360_core::RunStatus::Failed);
                return Err(error);
            }
        };
        for reply in &result.messages {
            if reply.author != verified_caller.id() {
                let mut signal = app
                    .run_trace_context(&result.run.id)
                    .map(|parent| telemetry::Operation::continue_from(telemetry::REPLY, &parent))
                    .unwrap_or_else(|| telemetry::Operation::start(telemetry::REPLY));
                signal.activity(
                    &result.run.id,
                    telemetry::Activity {
                        reply_ref: Some(telemetry::message_ref(&reply.id)),
                        ..Default::default()
                    },
                );
                let _scope = signal.enter_context();
                delivery
                    .deliver_reply(&message, &reply.content, &reply.id)
                    .inspect_err(|e| signal.reason(telemetry::Reason::from_error(e)))?;
                signal.success();
            }
        }
        if let Err(_error) = delivery.finish_progress_with_reason(
            &message,
            result.run.status,
            result.run.stop_reason,
        ) {
            tracing::warn!("Slack progress cleanup failed");
        }
        Ok(result)
    }
}
