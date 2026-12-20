//! Application entry adapters.
pub mod api;
pub mod cli;

use agent360_application::DispatchResult;
use agent360_core::telemetry::TraceContext;
use serde_json::{Value, json};

fn new_id() -> String {
    TraceContext::fresh().trace_id
}

/// Keep the concise response identical for HTTP and grouped CLI chat.
fn chat_summary(event: &str, thread: &str, result: &DispatchResult) -> Value {
    json!({"event_id":event,"thread":thread,"conversation":result.conversation,
        "run_id":result.run.id,"status":result.run.status,"content":agent360_application::messaging::reply_content(&result.run)})
}
mod cli_groups;
