//! Closed vocabulary shared by tracing, OTLP and local retention.
//! Never format caller data, raw error strings or provider responses here.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplicationLog {
    pub severity: &'static str,
    pub message: &'static str,
}

pub fn application_log(
    operation: &str,
    outcome: &str,
    reason: Option<Reason>,
) -> Option<ApplicationLog> {
    let (severity, message) = match outcome {
        FAILURE => (
            "ERROR",
            match operation {
                MODEL | PROVIDER_HTTP | PROVIDER_PARSE => "Model request failed",
                TOOL | TOOL_VALIDATE => "Tool invocation failed",
                DELIVERY | REPLY => "Reply delivery failed",
                STORAGE_READ => "Could not read stored state",
                STORAGE_WRITE => "Could not save state",
                WORKFLOW => "Workflow failed",
                IDENTITY => "Identity check failed",
                _ => "Operation failed",
            },
        ),
        REJECTED => ("WARN", "Request rejected"),
        FALLBACK => ("WARN", "Fallback selected"),
        CANCELLED => ("WARN", "Operation cancelled"),
        PAUSED => ("INFO", "Execution paused"),
        QUEUED => ("INFO", "Work queued"),
        _ if reason.is_some() => ("WARN", "Operation reported a diagnostic"),
        SUCCESS => (
            "INFO",
            match operation {
                DISPATCH => "Run dispatched",
                RUN => "Run completed",
                WORKFLOW => "Workflow completed",
                MODEL => "Model response received",
                TOOL => "Tool completed",
                APPROVAL => "Approval processed",
                RETRY => "Retry completed",
                SLACK_QUEUE => "Slack request queued",
                REPLY => "Reply sent to Slack",
                DELIVERY => "Delivery confirmed",
                RECONCILIATION => "State reconciled",
                STARTUP => "Application started",
                _ => return None,
            },
        ),
        _ => return None,
    };
    Some(ApplicationLog { severity, message })
}

impl Signal {
    pub fn application_log(&self) -> Option<ApplicationLog> {
        application_log(self.operation, self.outcome, self.reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_preserves_core_actions_and_diagnostics() {
        for action in [
            DISPATCH, WORKFLOW, STEP, MODEL, TOOL, APPROVAL, RETRY, DELIVERY,
        ] {
            assert!(key_step(action, SUCCESS, false));
        }
        assert!(!key_step(STORAGE_READ, SUCCESS, false));
        assert!(key_step(STORAGE_WRITE, FAILURE, false));
        assert!(key_step(PROVIDER_PARSE, SUCCESS, true));
    }
    #[test]
    fn milestones_and_diagnostics_do_not_mirror_routine_activity() {
        for op in [
            STORAGE_READ,
            STORAGE_WRITE,
            IDENTITY,
            CHECKPOINT,
            STEP,
            PROVIDER_HTTP,
        ] {
            assert!(application_log(op, SUCCESS, None).is_none());
            assert_eq!(
                application_log(op, FAILURE, Some(Reason::Timeout))
                    .unwrap()
                    .severity,
                "ERROR"
            );
        }
        assert_eq!(
            application_log(MODEL, SUCCESS, None).unwrap().message,
            "Model response received"
        );
        assert_eq!(
            application_log(POLICY, FALLBACK, None).unwrap().severity,
            "WARN"
        );
        assert!(application_log(STEP, SUCCESS, Some(Reason::Truncated)).is_some());
    }
}
