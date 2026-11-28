//! SDK entry points; concrete transports own parsing, listeners and authentication.
use crate::Application;
use agent360_core::{Result, RunStore};
use std::sync::Arc;

/// Executable startup for a configured application. The standard implementation
/// supplies concrete storage and transports outside the SDK dependency graph.
pub trait RunnableApplication {
    fn launch(self) -> Result<()>;
}

impl Application<'static, Arc<dyn RunStore>> {
    /// Launch an application definition using its configured deployment and policies.
    pub fn launch(application: impl RunnableApplication) -> Result<()> {
        application.launch()
    }
}

pub trait ApiAdapter<A>: Send {
    fn start(self, application: A) -> impl std::future::Future<Output = Result<()>> + Send;
}
/// A terminal host supplied by the executor or an application.
pub trait CliAdapter<A> {
    fn start(self, application: &A) -> Result<()>;
}
impl<S: RunStore> Application<'_, S> {
    pub async fn start_api<A: ApiAdapter<Self>>(self, adapter: A) -> Result<()> {
        adapter.start(self).await
    }
    pub fn start_cli<A: CliAdapter<Self>>(&self, adapter: A) -> Result<()> {
        adapter.start(self)
    }
}
