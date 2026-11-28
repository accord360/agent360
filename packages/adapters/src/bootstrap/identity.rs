use crate::incoming::api::http::{HeaderMap, IdentityVerifier};
use agent360_application::{VerifiedCaller, settings::SecretString};
use agent360_core::{Error, Result};
use std::sync::Arc;

type LinkPolicy = Box<dyn Fn(&str, &str) -> Result<VerifiedCaller>>;

#[derive(Default)]
pub struct IdentityPolicy {
    pub(crate) local: Option<VerifiedCaller>,
    pub(crate) api: Option<ApiIdentity>,
    pub(crate) link: Option<LinkPolicy>,
}

pub(crate) enum ApiIdentity {
    Trusted(Arc<dyn IdentityVerifier>),
    DemoBearer {
        caller: VerifiedCaller,
        loopback_token: SecretString,
    },
}

impl IdentityPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_local_caller(mut self, caller: VerifiedCaller) -> Self {
        self.local = Some(caller);
        self
    }

    pub fn with_api_verifier(mut self, verifier: Arc<dyn IdentityVerifier>) -> Self {
        self.api = Some(ApiIdentity::Trusted(verifier));
        self
    }

    /// An explicit demo policy. A non-loopback listener always needs a supplied token.
    pub fn with_demo_bearer(
        mut self,
        caller: VerifiedCaller,
        loopback_token: SecretString,
    ) -> Self {
        self.api = Some(ApiIdentity::DemoBearer {
            caller,
            loopback_token,
        });
        self
    }

    /// The host authorizes the operator and vetted external member for the named agent.
    pub fn with_slack_link_policy(
        mut self,
        policy: impl Fn(&str, &str) -> Result<VerifiedCaller> + 'static,
    ) -> Self {
        self.link = Some(Box::new(policy));
        self
    }
}

pub(crate) struct BearerIdentity {
    pub(crate) caller: VerifiedCaller,
    pub(crate) token: SecretString,
}

impl IdentityVerifier for BearerIdentity {
    fn verify(&self, headers: &HeaderMap) -> Result<VerifiedCaller> {
        agent360_core::telemetry::observe(agent360_core::telemetry::IDENTITY, || {
            let supplied = headers
                .get("authorization")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.strip_prefix("Bearer "));
            if supplied == Some(self.token.expose()) {
                Ok(self.caller.clone())
            } else {
                Err(Error("invalid local bearer token".into()))
            }
        })
    }
}
