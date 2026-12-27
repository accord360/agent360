//! In-process policy and receipts for model-proposed tool calls.
use crate::Result;
use serde_json::Value;
use std::{collections::BTreeSet, sync::Arc};

#[derive(Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

/// Trusted scope is supplied by the runtime, never by the model.
#[derive(Clone, PartialEq)]
pub struct ToolRequest {
    pub application: String,
    pub caller: String,
    pub conversation: Option<String>,
    pub agent: String,
    pub run_id: String,
    pub step_id: String,
    pub attempt: u32,
    pub generation: Option<i64>,
    pub turn_id: String,
    pub call: ToolCall,
}

/// The host returns the original approved snapshot, including the exact arguments.
#[derive(Clone)]
pub struct ToolApproval {
    pub request: ToolRequest,
    pub expires_at_ms: u64,
}

type Condition = dyn Fn(&ToolRequest) -> bool + Send + Sync;
type Lookup = dyn Fn(&ToolRequest) -> Option<ToolApproval> + Send + Sync;

#[derive(Clone, Default)]
pub struct ToolPolicy {
    allowed: Option<BTreeSet<String>>,
    protected: BTreeSet<String>,
    lookup: Option<Arc<Lookup>>,
    conditions: Vec<Arc<Condition>>,
    human: Vec<Arc<Condition>>,
}
impl std::fmt::Debug for ToolPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolPolicy")
            .field("allowed", &self.allowed)
            .field("protected", &self.protected)
            .finish_non_exhaustive()
    }
}
impl ToolPolicy {
    pub fn only(mut self, names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.allowed = Some(names.into_iter().map(Into::into).collect());
        self
    }
    pub fn require_approval(mut self, name: impl Into<String>) -> Self {
        self.protected.insert(name.into());
        self
    }
    /// Request a durable caller decision in addition to the host approval policy.
    pub fn ask_caller_when(
        mut self,
        condition: impl Fn(&ToolRequest) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.human.push(Arc::new(condition));
        self
    }
    pub fn asks_caller(&self, request: &ToolRequest) -> bool {
        self.human.iter().any(|f| f(request))
    }
    /// Additional restrictions are cumulative and evaluated on processed arguments.
    pub fn require_approval_when(
        mut self,
        condition: impl Fn(&ToolRequest) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.conditions.push(Arc::new(condition));
        self
    }
    /// This read-only lookup can be called repeatedly during preflight and dispatch.
    pub fn approvals(
        mut self,
        lookup: impl Fn(&ToolRequest) -> Option<ToolApproval> + Send + Sync + 'static,
    ) -> Self {
        self.lookup = Some(Arc::new(lookup));
        self
    }
    pub fn allows(&self, name: &str) -> bool {
        self.allowed
            .as_ref()
            .is_none_or(|names| names.contains(name))
    }
    pub fn requires_approval(&self, name: &str) -> bool {
        self.protected.contains(name)
    }
    pub fn permits(&self, request: &ToolRequest) -> bool {
        self.allows(&request.call.name)
            && (!(self.protected.contains(&request.call.name)
                || self.conditions.iter().any(|condition| condition(request)))
                || self
                    .lookup
                    .as_ref()
                    .and_then(|lookup| lookup(request))
                    .is_some_and(|approval| {
                        approval.request == *request
                            && crate::unix_time_ms() < approval.expires_at_ms
                    }))
    }
}

/// Private execution data. A receipt records an attempt, never a reusable authorization.
pub struct ToolReceipt {
    pub request: ToolRequest,
    pub result: Result<Value>,
}
