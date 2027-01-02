//! Stable telemetry names. IDs belong in spans and logs only. Labels must have bounded values.
macro_rules! vocabulary {
    ($($group:ident { $($name:ident = $value:expr),* $(,)? })*) => {
        $(pub mod $group { $(pub const $name:&str=$value;)* })*
        /// Wire values shared by the SDK and Studio.
        pub fn catalog()->serde_json::Value {
            let mut values=serde_json::json!({});
            $(values[stringify!($group)]=serde_json::json!({});
              $(values[stringify!($group)][stringify!($name)]=serde_json::Value::from($group::$name);)*
            )*
            values
        }
    };
}
vocabulary! {
 operation {POLICY=crate::telemetry::POLICY,PROVIDER_HTTP=crate::telemetry::PROVIDER_HTTP,PROVIDER_PARSE=crate::telemetry::PROVIDER_PARSE,TOOL_VALIDATE=crate::telemetry::TOOL_VALIDATE,SLACK_QUEUE=crate::telemetry::SLACK_QUEUE,SLACK_STATUS=crate::telemetry::SLACK_STATUS,SLACK_WORK=crate::telemetry::SLACK_WORK,REPLY=crate::telemetry::REPLY,ADMIN=crate::telemetry::ADMIN,RETRY=crate::telemetry::RETRY,RUN = crate::telemetry::RUN,WORKFLOW = crate::telemetry::WORKFLOW,STEP = crate::telemetry::STEP,CHECKPOINT = crate::telemetry::CHECKPOINT,RECONCILIATION = crate::telemetry::RECONCILIATION,APPROVAL = crate::telemetry::APPROVAL,DISPATCH = crate::telemetry::DISPATCH,MODEL = crate::telemetry::MODEL,TOOL = crate::telemetry::TOOL,AGENT = crate::telemetry::AGENT,SUBWORKFLOW = crate::telemetry::SUBWORKFLOW,DELEGATION = crate::telemetry::DELEGATION,PYTHON = crate::telemetry::PYTHON,MEMORY = crate::telemetry::MEMORY,STARTUP = crate::telemetry::STARTUP,CONFIGURATION = crate::telemetry::CONFIGURATION,HTTP = crate::telemetry::HTTP,CLI = crate::telemetry::CLI,IDENTITY = crate::telemetry::IDENTITY,SLACK_ACCEPT = crate::telemetry::SLACK_ACCEPT,SLACK_SOCKET = crate::telemetry::SLACK_SOCKET,SLACK_AUTH = crate::telemetry::SLACK_AUTH,DELIVERY = crate::telemetry::DELIVERY,STORAGE_OPEN = crate::telemetry::STORAGE_OPEN,STORAGE_READ = crate::telemetry::STORAGE_READ,STORAGE_WRITE = crate::telemetry::STORAGE_WRITE,SCHEDULER = crate::telemetry::SCHEDULER}
 event { APPLICATION="agent360.application", DIAGNOSTIC="agent360.diagnostic", COMPLETED = crate::telemetry::SIGNAL, STARTED="agent360.run.started", RETRY="agent360.run.retry", RESUMED="agent360.run.resumed", APPROVAL="agent360.approval", RECOVERY="agent360.recovery", DELIVERY="agent360.delivery", CANCELLED="agent360.run.cancelled" }
 attribute { KEY_STEP="agent360.key_step", TARGET="agent360.target", TURN="agent360.turn", ATTEMPT="agent360.attempt", CALL="agent360.call", QUESTION_REF="agent360.question.ref", REPLY_REF="agent360.reply.ref", LOG_VERSION="agent360.log.version", REASON="agent360.reason", RUN_ID="agent360.run.id", EXECUTION_ID="agent360.execution.id", TRIGGER_KIND="agent360.trigger.kind", AGENT_ID="agent360.agent.id", WORKFLOW_ID="agent360.workflow.id", STEP_ID="agent360.step.id", TOOL_NAME="gen_ai.tool.name", PROVIDER="gen_ai.provider.name", MODEL="gen_ai.request.model", REVISION="agent360.config.generation", INPUT_TOKENS="gen_ai.usage.input_tokens", OUTPUT_TOKENS="gen_ai.usage.output_tokens", ERROR_TYPE="error.type", DURATION_SECONDS="duration_seconds", TRACE_ID = crate::telemetry::TRACE_ID_KEY, SPAN_ID = crate::telemetry::SPAN_ID_KEY, PARENT_SPAN_ID = crate::telemetry::PARENT_SPAN_ID_KEY }
 resource { SERVICE_NAME="service.name", SERVICE_VERSION="service.version", ENVIRONMENT="deployment.environment.name" }
 metric { DIAGNOSTICS="agent360_diagnostics_total", COUNT = crate::telemetry::COUNT, DURATION = crate::telemetry::DURATION, STARTS="agent360.runs.started", RETRIES="agent360_retries_total", CONNECTIONS="agent360_connections", IN_FLIGHT="agent360_operations_in_flight", DROPPED="agent360.telemetry.dropped" }
 unit { SECONDS="s", COUNT="1" }
 label { OPERATION = crate::telemetry::OPERATION_KEY, OUTCOME = crate::telemetry::OUTCOME_KEY, TRIGGER_KIND="agent360.trigger.kind" }
 outcome { QUEUED=crate::telemetry::QUEUED,FALLBACK=crate::telemetry::FALLBACK, SUCCESS = crate::telemetry::SUCCESS, FAILURE = crate::telemetry::FAILURE, PAUSED = crate::telemetry::PAUSED, REJECTED = crate::telemetry::REJECTED, CANCELLED = crate::telemetry::CANCELLED }
 trigger { USER_MESSAGE="user_message", WEBHOOK="webhook", CRON="cron" }
 surface { WEB="web", SLACK="slack" }
 propagation { TRACEPARENT = crate::telemetry::TRACEPARENT, TRACESTATE="tracestate" }
}
