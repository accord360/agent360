//! Opaque service grants and origin-bound replies for authenticated hosts.
use crate::incoming::api::http::{HeaderMap, SlackVerifier};
use agent360_core::{Error, Result, StateStore, unix_time_ms};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
fn denied() -> Error {
    Error("connection unavailable".into())
}
#[derive(Default)]
pub struct Connections {
    grants: BTreeMap<(String, String), Grant>,
}
struct Grant {
    version: String,
    scopes: BTreeSet<String>,
    expires: u64,
    secret: String,
}
pub struct CredentialRef {
    key: (String, String),
    version: String,
    scopes: BTreeSet<String>,
}
impl Connections {
    pub fn install(
        &mut self,
        subject: &str,
        service: &str,
        scopes: BTreeSet<String>,
        expires: u64,
        secret: String,
    ) -> Result<()> {
        if subject.is_empty()
            || service.is_empty()
            || secret.is_empty()
            || expires <= unix_time_ms()
        {
            return Err(denied());
        }
        self.grants.insert(
            (subject.into(), service.into()),
            Grant {
                version: agent360_core::telemetry::TraceContext::fresh().trace_id,
                scopes,
                expires,
                secret,
            },
        );
        Ok(())
    }
    pub fn revoke(&mut self, subject: &str, service: &str) {
        self.grants.remove(&(subject.into(), service.into()));
    }
    pub fn lease(
        &self,
        subject: &str,
        service: &str,
        scopes: BTreeSet<String>,
    ) -> Result<CredentialRef> {
        let key = (subject.into(), service.into());
        let g = self.grants.get(&key).ok_or_else(denied)?;
        if g.expires <= unix_time_ms() || scopes.is_empty() || !scopes.is_subset(&g.scopes) {
            return Err(denied());
        }
        Ok(CredentialRef {
            key,
            version: g.version.clone(),
            scopes,
        })
    }
    /// Only trusted transport code receives the secret. Errors are sanitized.
    pub fn send(
        &self,
        lease: &CredentialRef,
        scope: &str,
        transport: impl FnOnce(&str) -> Result<()>,
    ) -> Result<()> {
        let g = self.grants.get(&lease.key).ok_or_else(denied)?;
        if lease.version != g.version
            || !lease.scopes.contains(scope)
            || g.expires <= unix_time_ms()
        {
            return Err(denied());
        }
        transport(&g.secret).map_err(|_| denied())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Origin {
    thread: String,
    event: String,
    user: String,
    connection: String,
}
pub struct Channel<'a> {
    pub tenant: &'a str,
    pub connection: &'a str,
    pub verifier: &'a dyn SlackVerifier,
    pub store: &'a dyn StateStore,
}
impl Channel<'_> {
    /// Verify the exact synthetic channel envelope before consulting the receipt.
    pub fn reply(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        authorize: impl Fn(&str, &str) -> bool,
        send: impl FnOnce(&str, &str, &str) -> Result<String>,
    ) -> Result<String> {
        if body.len() > 65536 || self.tenant.is_empty() || self.connection.is_empty() {
            return Err(denied());
        }
        self.verifier.verify(headers, body).map_err(|_| denied())?;
        let o: Origin = serde_json::from_slice(body).map_err(|_| denied())?;
        if o.connection != self.connection
            || [&o.thread, &o.event, &o.user]
                .iter()
                .any(|s| s.trim().is_empty())
            || !authorize(&o.user, &o.thread)
        {
            return Err(denied());
        }
        let scope = json!(["reply-v1", self.tenant, self.connection]).to_string();
        let key = json!([o.user, o.thread, o.event]).to_string();
        let rev = match self
            .store
            .compare_exchange(&scope, &key, None, json!({"pending":true}))
        {
            Ok(v) => v,
            Err(_) => {
                return self
                    .store
                    .load(&scope, &key)?
                    .and_then(|r| r.value["receipt"].as_str().map(str::to_owned))
                    .ok_or_else(|| Error("reply requires reconciliation".into()));
            }
        };
        let receipt = send(&o.user, &o.thread, &o.event).map_err(|_| denied())?;
        if receipt.is_empty() || receipt.len() > 128 {
            return Err(denied());
        }
        self.store
            .compare_exchange(&scope, &key, Some(rev), json!({"receipt":receipt}))?;
        Ok(receipt)
    }
}
