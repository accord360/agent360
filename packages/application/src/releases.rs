//! Host-verified immutable artifact references and portable local routing.
pub(crate) mod reviewed;
use agent360_core::{Error, Result, StateStore, unix_time_ms};
pub use reviewed::{Prepared, ProjectEnvironment, ReleaseHost, Reviewed, publication};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Compatibility {
    Verified,
    Replaced(String),
    Unsupported,
    Unknown,
}
pub trait MigrationSuite {
    fn compiled(&self, operation: &str, source: &str, target: &str) -> Option<Compatibility>;
}
pub fn check(
    suite: &dyn MigrationSuite,
    operation: &str,
    source: &str,
    target: &str,
) -> Compatibility {
    if [operation, source, target].iter().any(|s| s.is_empty()) {
        return Compatibility::Unknown;
    }
    suite
        .compiled(operation, source, target)
        .unwrap_or(Compatibility::Unknown)
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artifact {
    pub digest: String,
    pub release: String,
    pub definitions: BTreeMap<String, String>,
}
#[derive(Clone, Serialize, Deserialize, Default)]
struct Deployment {
    artifacts: BTreeMap<String, Artifact>,
    active: Option<String>,
    runs: BTreeMap<String, String>,
}
pub struct Backup {
    tenant: String,
    application: String,
    state: Deployment,
}
pub struct Environment<'a> {
    store: &'a dyn StateStore,
    tenant: &'a str,
    app: &'a str,
    key: String,
    authorize: &'a dyn Fn(Action) -> bool,
}
#[derive(Clone, Copy)]
pub enum Action {
    Read,
    Promote,
    Admit,
    Backup,
    Restore,
    Policy,
    Audit,
}
fn unavailable() -> Error {
    Error("environment operation denied".into())
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Policy {
    pub tenant: String,
    pub installation: String,
    pub revision: u64,
    pub expires_ms: u64,
    pub roles: BTreeMap<String, BTreeSet<String>>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Audit {
    pub policy_revision: u64,
    pub at: u64,
    pub permitted: bool,
    pub subject: String,
    pub role: String,
}
#[derive(Default, Serialize, Deserialize)]
struct Identity {
    policy: Option<Policy>,
    audit: Vec<Audit>,
}
impl<'a> Environment<'a> {
    pub fn open(
        store: &'a dyn StateStore,
        tenant: &'a str,
        app: &'a str,
        installation: &str,
        authorize: &'a dyn Fn(Action) -> bool,
    ) -> Result<Self> {
        if [tenant, app, installation]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err(unavailable());
        }
        Ok(Self {
            store,
            tenant,
            app,
            key: serde_json::json!([tenant, app, installation]).to_string(),
            authorize,
        })
    }
    fn access(&self, action: Action) -> Result<()> {
        if !(self.authorize)(action) {
            return Err(unavailable());
        }
        Ok(())
    }
    fn load<T: Default + serde::de::DeserializeOwned>(
        &self,
        scope: &str,
    ) -> Result<(Option<u64>, T)> {
        match self.store.load(scope, &self.key)? {
            Some(row) => Ok((
                Some(row.revision),
                serde_json::from_value(row.value).map_err(|_| unavailable())?,
            )),
            None => Ok((None, T::default())),
        }
    }
    fn write(&self, rev: Option<u64>, state: Deployment) -> Result<u64> {
        self.store
            .compare_exchange("deploy-v1", &self.key, rev, serde_json::json!(state))
    }
    pub fn promote(
        &self,
        expected: Option<u64>,
        artifact: Artifact,
        reviewed: impl FnOnce(&Artifact) -> bool,
    ) -> Result<u64> {
        self.access(Action::Promote)?;
        let (rev, mut state) = self.load::<Deployment>("deploy-v1")?;
        if rev != expected
            || artifact.digest.len() != 64
            || !artifact.digest.bytes().all(|b| b.is_ascii_hexdigit())
            || artifact.release.is_empty()
            || artifact.definitions.is_empty()
            || !reviewed(&artifact)
            || state
                .artifacts
                .get(&artifact.digest)
                .is_some_and(|v| v != &artifact)
        {
            return Err(unavailable());
        }
        state.active = Some(artifact.digest.clone());
        state.artifacts.insert(artifact.digest.clone(), artifact);
        self.write(rev, state)
    }
    pub fn revision(&self) -> Result<Option<u64>> {
        self.access(Action::Read)?;
        Ok(self.load::<Deployment>("deploy-v1")?.0)
    }
    pub fn active(&self) -> Result<Option<Artifact>> {
        self.access(Action::Read)?;
        let (_, state) = self.load::<Deployment>("deploy-v1")?;
        state
            .active
            .map(|id| state.artifacts.get(&id).cloned().ok_or_else(unavailable))
            .transpose()
    }
    pub fn resolve(&self, run: &str) -> Result<Artifact> {
        self.resolve_checked(run, |_| true)
    }
    /// Validate the selected release before creating a pin for a new run.
    pub fn resolve_checked(
        &self,
        run: &str,
        compatible: impl FnOnce(&Artifact) -> bool,
    ) -> Result<Artifact> {
        self.access(Action::Read)?;
        if run.trim().is_empty() {
            return Err(unavailable());
        }
        let (rev, mut state) = self.load::<Deployment>("deploy-v1")?;
        if let Some(digest) = state.runs.get(run) {
            return state
                .artifacts
                .get(digest)
                .filter(|v| compatible(v))
                .cloned()
                .ok_or_else(unavailable);
        }
        self.access(Action::Admit)?;
        let digest = state.active.clone().ok_or_else(unavailable)?;
        let artifact = state
            .artifacts
            .get(&digest)
            .cloned()
            .ok_or_else(unavailable)?;
        if !compatible(&artifact) {
            return Err(unavailable());
        }
        state.runs.insert(run.into(), digest);
        self.write(rev, state)?;
        Ok(artifact)
    }
    pub fn backup(&self) -> Result<Backup> {
        self.access(Action::Backup)?;
        let (_, state) = self.load::<Deployment>("deploy-v1")?;
        if state.active.is_none() {
            return Err(unavailable());
        }
        Ok(Backup {
            tenant: self.tenant.into(),
            application: self.app.into(),
            state,
        })
    }
    pub fn restore(&self, snapshot: &Backup, available: impl Fn(&Artifact) -> bool) -> Result<u64> {
        self.access(Action::Restore)?;
        if snapshot.tenant != self.tenant
            || snapshot.application != self.app
            || !snapshot.state.artifacts.values().all(available)
        {
            return Err(unavailable());
        }
        self.write(None, snapshot.state.clone())
    }
    pub fn install(
        &self,
        policy: Policy,
        authenticated: impl FnOnce(&Policy) -> bool,
    ) -> Result<()> {
        self.access(Action::Policy)?;
        let (rev, mut state) = self.load::<Identity>("identity-v1")?;
        if policy.tenant != self.tenant
            || policy.installation != self.key
            || policy.expires_ms <= unix_time_ms()
            || policy.revision == 0
            || state
                .policy
                .as_ref()
                .is_some_and(|p| p.revision >= policy.revision)
            || !authenticated(&policy)
        {
            return Err(unavailable());
        }
        state.policy = Some(policy);
        self.store
            .compare_exchange("identity-v1", &self.key, rev, serde_json::json!(state))?;
        Ok(())
    }
    pub fn installation(&self) -> &str {
        &self.key
    }
    pub fn authorize_subject(&self, verified_subject: &str, role: &str) -> Result<()> {
        let (rev, mut state) = self.load::<Identity>("identity-v1")?;
        let at = unix_time_ms();
        let permitted = state.policy.as_ref().is_some_and(|p| {
            p.expires_ms > at
                && p.roles
                    .get(verified_subject)
                    .is_some_and(|roles| roles.contains(role))
        });
        state.audit.push(Audit {
            at,
            policy_revision: state.policy.as_ref().map_or(0, |p| p.revision),
            subject: verified_subject.into(),
            role: role.into(),
            permitted,
        });
        if state.audit.len() > 1024 {
            state.audit.remove(0);
        }
        self.store
            .compare_exchange("identity-v1", &self.key, rev, serde_json::json!(state))?;
        if !permitted {
            return Err(unavailable());
        }
        Ok(())
    }
    pub fn audit(&self) -> Result<Vec<Audit>> {
        self.access(Action::Audit)?;
        Ok(self.load::<Identity>("identity-v1")?.1.audit)
    }
}
