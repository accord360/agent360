//! Neutral outbound effects. Adapters own addressing, authentication and protocol.
use crate::{Invocation, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryInput {
    pub recipient: String,
    pub content: Value,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeliveryRequest {
    pub idempotency_key: String,
    pub recipient: String,
    pub content: Value,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeliveryReceipt {
    pub id: String,
    pub metadata: Value,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeliveryOutcome {
    Delivered {
        receipt: DeliveryReceipt,
    },
    Retryable {
        message: String,
        retry_at_unix_ms: Option<u64>,
    },
    Rejected {
        message: String,
    },
    Uncertain {
        message: String,
    },
}
/// An infrastructure error must not disguise an uncertain effect as safe to retry.
/// Implementations must durably deduplicate or return Uncertain on ambiguous sends.
pub trait DeliverySink: Send + Sync {
    /// Inspect a durable outcome without making an external request.
    fn recorded(&self, _request: &DeliveryRequest) -> Result<Option<DeliveryOutcome>> {
        Ok(None)
    }
    fn validate(&self, _request: &DeliveryRequest, context: &Invocation) -> Result<()> {
        context.check_control()
    }
    fn reconcile(&self, _request: &DeliveryRequest, _outcome: &DeliveryOutcome) -> Result<()> {
        Ok(())
    }
    fn send(&self, request: &DeliveryRequest, context: &Invocation) -> Result<DeliveryOutcome>;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FanOutItem {
    pub key: String,
    pub input: Value,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FanOutInput {
    pub items: Vec<FanOutItem>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FanOutOptions {
    pub max_children: usize,
    pub concurrency: usize,
}
impl Default for FanOutOptions {
    fn default() -> Self {
        Self {
            max_children: 128,
            concurrency: 4,
        }
    }
}
impl FanOutOptions {
    pub fn validate(&self) -> Result<()> {
        if self.max_children == 0 || self.concurrency == 0 || self.concurrency > self.max_children {
            return Err(crate::Error(
                "invalid fan-out batch/concurrency bounds".into(),
            ));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChildOutcome {
    pub key: String,
    pub run_id: String,
    pub status: crate::RunStatus,
    pub output: Option<Value>,
    pub error: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FanOutReport {
    pub children: Vec<ChildOutcome>,
}

/// Destination intent refers to application conversation identities, never raw transport channels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NotificationConversation {
    Existing { conversation_id: String },
    New,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notification {
    pub text: String,
    pub conversation: NotificationConversation,
}
/// Application-verified addressing. Transport thread references remain opaque to core.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedNotification {
    pub conversation_id: String,
    pub user_id: String,
    pub principal: String,
    pub surface: String,
    pub agent: String,
    pub installation: String,
    pub external_user: String,
    pub thread_ref: Option<String>,
    pub text: String,
}
