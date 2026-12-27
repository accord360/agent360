//! Provider recovery never changes grants, provider options or the stored transcript.
use agent360_core::{Message, ModelRequest, ProviderError, ProviderErrorKind as Kind, Role};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderRepair {
    Pass,
    Stop,
    Retry,
    Fallback(&'static str),
    WithoutHistory,
    Continue,
}
type Handler = Arc<dyn Fn(&ProviderError, usize) -> ProviderRepair + Send + Sync>;
#[derive(Clone)]
pub struct ErrorProcessors {
    handlers: Vec<(&'static str, Handler)>,
    limit: usize,
}
impl Default for ErrorProcessors {
    fn default() -> Self {
        Self {
            handlers: Vec::new(),
            limit: 3,
        }
    }
}
impl std::fmt::Debug for ErrorProcessors {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ErrorProcessors")
            .field("limit", &self.limit)
            .field(
                "ids",
                &self.handlers.iter().map(|h| h.0).collect::<Vec<_>>(),
            )
            .finish()
    }
}
impl ErrorProcessors {
    pub fn max_retries(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
    pub fn on(
        mut self,
        id: &'static str,
        handler: impl Fn(&ProviderError, usize) -> ProviderRepair + Send + Sync + 'static,
    ) -> Self {
        if let Some(existing) = self.handlers.iter_mut().find(|item| item.0 == id) {
            existing.1 = Arc::new(handler);
        } else {
            self.handlers.push((id, Arc::new(handler)));
        }
        self
    }
    pub fn for_request(&self, mut local: Self) -> Self {
        if let Some(memory) = self.handlers.iter().find(|h| h.0 == "memory") {
            local.handlers.retain(|h| h.0 != "memory");
            local.handlers.insert(0, memory.clone());
        }
        local.limit = local.limit.min(self.limit);
        local
    }
    pub(crate) fn repair(
        &self,
        err: &ProviderError,
        retries: usize,
        request: &mut ModelRequest,
        history: usize,
        allowed: &std::collections::BTreeSet<String>,
    ) -> bool {
        use ProviderRepair::*;
        if retries >= self.limit
            || err.retry_after_seconds.is_some_and(|s| s > 0)
            || !matches!(
                err.kind,
                Kind::InvalidRequest
                    | Kind::UnsupportedContent
                    | Kind::Server
                    | Kind::Transport
                    | Kind::Timeout
            )
            || matches!(err.parameter, Some("quota" | "credentials"))
        {
            return false;
        }
        let configured = |id: &str| self.handlers.iter().any(|h| h.0 == id);
        let action = self
            .handlers
            .iter()
            .map(|h| (h.1)(err, retries))
            .find(|a| *a != Pass)
            .unwrap_or_else(|| match (err.kind, err.parameter) {
                (Kind::InvalidRequest, Some("history"))
                    if !configured("history") && retries == 0 =>
                {
                    WithoutHistory
                }
                (Kind::InvalidRequest, Some("prefill"))
                    if !configured("prefill") && retries == 0 =>
                {
                    Continue
                }
                (Kind::Transport | Kind::Server, Some("retryable"))
                    if !configured("transient") && retries < 2 =>
                {
                    Retry
                }
                _ => Stop,
            });
        match action {
            Retry => true,
            Fallback(model)
                if allowed.contains(model) && request.model != model && retries == 0 =>
            {
                request.model = model.to_owned();
                true
            }
            WithoutHistory
                if history > 0 && retries == 0 && request.messages.len() > history + 1 =>
            {
                request.messages.drain(1..=history);
                true
            }
            Continue if retries == 0 => {
                request
                    .messages
                    .push(Message::text(Role::User, "Continue."));
                true
            }
            _ => false,
        }
    }
}
