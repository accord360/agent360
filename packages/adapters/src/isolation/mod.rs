//! Scoped, host-issued resource leases. No ambient filesystem, network or microphone access.
mod sandbox;
mod sessions;
mod workspace;
pub use sandbox::*;
pub use sessions::*;
pub use workspace::*;

use agent360_core::{Error, Result, unix_time_ms};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

fn denied() -> Error {
    Error("resource unavailable or access denied".into())
}

#[derive(Clone)]
pub struct Grant {
    scope: String,
    expires: u64,
    revoked: Arc<AtomicBool>,
    capabilities: BTreeSet<String>,
}
impl Grant {
    /// Issue only from authenticated host policy. Clones share revocation.
    pub fn issue(scope: &str, expires: u64, permissions: &[&str]) -> Result<Self> {
        if scope.trim().is_empty() || expires <= unix_time_ms() {
            return Err(denied());
        }
        Ok(Self {
            scope: scope.into(),
            expires,
            revoked: Arc::default(),
            capabilities: permissions.iter().map(|x| x.to_string()).collect(),
        })
    }
    pub fn revoke(&self) {
        self.revoked.store(true, Ordering::Release)
    }
    fn check(&self, scope: &str, permission: &str) -> Result<()> {
        if self.scope != scope || self.expired() || !self.capabilities.contains(permission) {
            return Err(denied());
        }
        Ok(())
    }
    fn expired(&self) -> bool {
        self.revoked.load(Ordering::Acquire) || self.expires <= unix_time_ms()
    }
}
fn hash(value: &impl serde::Serialize) -> Result<String> {
    let bytes = serde_json::to_vec(value).map_err(|_| denied())?;
    use base64::Engine;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(bytes)))
}

#[derive(Clone, serde::Serialize)]
pub struct Skill {
    pub version: String,
    pub instructions: String,
    pub resources: BTreeMap<String, String>,
    pub capabilities: BTreeSet<String>,
}
impl Skill {
    pub fn digest(&self) -> Result<String> {
        hash(self)
    }
    /// Verify both the review pin and the host grant before exposing any instructions.
    pub fn activate<'a>(&'a self, pin: &str, grant: &'a Grant) -> Result<ContextDelta<'a>> {
        if self.version.is_empty() || self.digest()? != pin {
            return Err(denied());
        }
        grant.check(pin, "activate")?;
        Ok(ContextDelta { skill: self, grant })
    }
}
pub struct ContextDelta<'a> {
    skill: &'a Skill,
    grant: &'a Grant,
}
impl ContextDelta<'_> {
    pub fn instructions(&self) -> Result<&str> {
        self.grant.check(&self.grant.scope, "activate")?;
        Ok(&self.skill.instructions)
    }
    pub fn resource(&self, name: &str) -> Result<&str> {
        self.instructions()?;
        self.skill
            .resources
            .get(name)
            .map(String::as_str)
            .ok_or_else(denied)
    }
    pub fn authorize(&self, capability: &str) -> Result<()> {
        if !self.skill.capabilities.contains(capability) {
            return Err(denied());
        }
        self.grant.check(&self.grant.scope, capability)
    }
}

pub mod mounted;
