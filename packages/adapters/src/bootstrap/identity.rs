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
    pub(crate) demo_studio_inference: bool,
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

    /// Allow the demo Studio operator to confirm individual private model tests.
    /// Custom API verifiers still own their own inference grants.
    pub fn with_demo_studio_inference(mut self) -> Self {
        self.demo_studio_inference = true;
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
    pub(crate) studio: Option<SecretString>,
    pub(crate) allow_studio_inference: bool,
}

impl IdentityVerifier for BearerIdentity {
    fn webhook_auth_method(&self) -> Option<&'static str> {
        Some("Bearer token")
    }
    fn external_test_inference(&self, headers: &HeaderMap) -> bool {
        self.allow_studio_inference && self.studio_access(headers).is_some()
    }
    fn studio_access(
        &self,
        headers: &HeaderMap,
    ) -> Option<crate::incoming::api::http::StudioAccess> {
        let supplied = headers
            .get("authorization")?
            .to_str()
            .ok()?
            .strip_prefix("Bearer ")?;
        if supplied != self.studio.as_ref()?.expose() {
            return None;
        }
        Some(crate::incoming::api::http::StudioAccess {
            caller: self.caller.clone(),
            traces: true,
            execute: true,
            edit: true,
            preview: true,
            publish: true,
            components: None,
        })
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_and_studio_credentials_are_separate() -> Result<()> {
        let mut verifier = BearerIdentity {
            caller: VerifiedCaller::new("local")?,
            token: SecretString::new("chat"),
            studio: None,
            allow_studio_inference: IdentityPolicy::new().demo_studio_inference,
        };
        let mut headers = HeaderMap::new();
        headers.insert("authorization", "Bearer studio".parse().unwrap());
        assert!(verifier.studio_access(&headers).is_none());
        verifier.studio = Some(SecretString::new("studio"));
        assert!(verifier.studio_access(&headers).is_some());
        assert!(!verifier.external_test_inference(&headers));
        verifier.allow_studio_inference = IdentityPolicy::new()
            .with_demo_studio_inference()
            .demo_studio_inference;
        assert!(verifier.external_test_inference(&headers));
        assert!(verifier.verify(&headers).is_err());
        headers.insert("authorization", "Bearer chat".parse().unwrap());
        assert!(verifier.studio_access(&headers).is_none());
        assert!(verifier.verify(&headers).is_ok());
        assert!(!verifier.external_test_inference(&headers));
        Ok(())
    }
}
