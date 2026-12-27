//! Host policy requests contain identifiers only. These objects are never wire credentials.
use crate::unix_time_ms;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    MemoryTool {
        agent: String,
        memory: String,
        thread: String,
        placement: String,
        tool: String,
        resource: Option<String>,
    },
    InspectRun(String),
    SubscribeRun(String),
    CancelRun(String),
    RetryChild {
        parent: String,
        child: String,
    },
    Decide {
        run: String,
        step: String,
        allow: bool,
    },
    ResumeRun(String),
    ReconcileEffect {
        run: String,
        step: String,
    },
    ReconcileDelivery(String),
    Dispatch {
        trigger: String,
        target: Option<String>,
        surface: Option<String>,
        thread: Option<String>,
    },
    SubscribeChat {
        agent: String,
        surface: String,
        thread: String,
    },
    MessageAction {
        name: String,
        agent: String,
        surface: String,
        thread: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessRequest {
    pub application: String,
    pub subject: String,
    pub operation: Operation,
}

#[derive(Clone)]
pub struct Grant {
    pub request: AccessRequest,
    pub expires_at_ms: u64,
}
impl Grant {
    pub fn permits(&self, request: &AccessRequest) -> bool {
        self.request == *request && unix_time_ms() < self.expires_at_ms
    }
}

/// Called synchronously at protected boundaries, including immediately before
/// each stream emission. Use a fast local policy snapshot. Return None on error.
pub trait Authorizer: Send + Sync {
    fn check(&self, request: &AccessRequest) -> Option<Grant>;
}

impl<F> Authorizer for F
where
    F: Fn(&AccessRequest) -> Option<Grant> + Send + Sync,
{
    fn check(&self, request: &AccessRequest) -> Option<Grant> {
        self(request)
    }
}
