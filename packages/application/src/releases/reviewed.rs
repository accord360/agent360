//! Environment-local routing for independently reviewed catalog records.
//! Keep the historical artifact-only API separate from reviewed deployments.
pub mod publication;
use super::{Action, Environment, unavailable};
use crate::{
    Workspace,
    git::{self, Activation, Evidence, Reference, RunPin, Verified},
};
use agent360_core::{Error, Result, StateStore, unix_time_ms};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const SCOPE: &str = agent360_core::catalog::REVIEWED_DEPLOYMENTS;

pub(crate) fn has_authority(
    store: &dyn StateStore,
    w: &Workspace,
    app: &str,
    scope: &str,
) -> Result<bool> {
    let key = serde_json::json!([w.tenant, app, scope]).to_string();
    Ok(store
        .load(SCOPE, &key)?
        .is_some_and(|s| !s.value["authority"].is_null()))
}

/// Trusted host boundary. Revalidate current grants, storage/schema compatibility,
/// live artifact availability and secret bindings for this exact scope on every call.
/// Return the independently verified index (e.g. CatalogStore::read_git).
pub trait ReleaseHost: Send + Sync {
    fn publisher(&self) -> Option<&dyn publication::Publisher> {
        None
    }
    fn allowed(&self, workspace: &Workspace, application: &str, action: Action) -> bool;
    fn catalog(&self, workspace: &Workspace, reference: &Reference) -> Result<Verified>;
    fn verify(
        &self,
        workspace: &Workspace,
        reference: &Reference,
        configuration: &str,
    ) -> Result<()>;
    fn source(&self, _caller: &str, _read: git::Read<'_>) -> bool {
        false
    }
}
impl std::fmt::Debug for dyn ReleaseHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReleaseHost")
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct Reviewed {
    pub activation: Activation,
    pub configuration: String,
    pub at_ms: u64,
    pub restored_from: Option<i64>,
}
#[derive(Default, Serialize, Deserialize)]
struct Ledger {
    #[serde(default)]
    authority: Option<publication::Target>,
    #[serde(default)]
    decisions: BTreeMap<i64, publication::Decision>,
    // Highest generation is the active pointer. Never evict referenced releases.
    history: BTreeMap<i64, Reviewed>,
    roots: BTreeMap<String, i64>,
}

pub struct Prepared {
    pub(crate) workspace: Workspace,
    pub(crate) reference: Reference,
    pub(crate) configuration: String,
    pub(crate) evidence: Evidence,
}
pub struct ProjectEnvironment<'a> {
    env: Environment<'a>,
    workspace: &'a Workspace,
    host: &'a dyn ReleaseHost,
}
impl<'a> Environment<'a> {
    pub fn project(
        store: &'a dyn StateStore,
        workspace: &'a Workspace,
        application: &'a str,
        host: &'a dyn ReleaseHost,
    ) -> Result<ProjectEnvironment<'a>> {
        let scope = workspace.scope(application)?;
        Ok(ProjectEnvironment {
            env: Self::open(store, &workspace.tenant, application, &scope, &|_| false)?,
            workspace,
            host,
        })
    }
}
impl ProjectEnvironment<'_> {
    fn allow(&self, action: Action) -> Result<()> {
        if self.host.allowed(self.workspace, self.env.app, action) {
            Ok(())
        } else {
            Err(unavailable())
        }
    }
    fn load(&self) -> Result<(Option<u64>, Ledger)> {
        let (rev, ledger) = self.env.load::<Ledger>(SCOPE)?;
        if let Some((n, r)) = ledger.history.last_key_value() {
            if *n != r.activation.generation {
                return Err(unavailable());
            }
            r.activation.validate(self.workspace, self.env.app)?;
        }
        Ok((rev, ledger))
    }
    fn validate(&self, r: &Reviewed) -> Result<()> {
        r.activation.validate(self.workspace, self.env.app)?;
        let expected = &r.activation.release;
        self.host
            .verify(self.workspace, expected, &r.configuration)
            .map_err(|_| Error("retained release unavailable, incompatible or revoked".into()))?;
        let index = self
            .host
            .catalog(self.workspace, expected)
            .map_err(|_| unavailable())?;
        if index.candidate().reference()? != *expected {
            return Err(git::drift());
        }
        Ok(())
    }
    pub fn history(&self) -> Result<Vec<Reviewed>> {
        self.allow(Action::Audit)?;
        Ok(self.load()?.1.history.into_values().collect())
    }
    pub fn active(&self) -> Result<Option<Reviewed>> {
        self.allow(Action::Read)?;
        Ok(self.load()?.1.history.pop_last().map(|(_, r)| r))
    }
    pub fn activate(&self, expected: Option<i64>, prepared: &Prepared) -> Result<Reviewed> {
        self.allow(Action::Promote)?;
        if &prepared.workspace != self.workspace {
            return Err(unavailable());
        }
        prepared.evidence.require_clean(&prepared.reference.build)?;
        self.switch(
            expected,
            prepared.reference.clone(),
            prepared.configuration.clone(),
            None,
            None,
        )
    }
    pub fn rollback(&self, expected: i64, prior: &Reviewed) -> Result<Reviewed> {
        self.allow(Action::Promote)?;
        let a = &prior.activation;
        a.validate(self.workspace, self.env.app)?;
        if a.generation >= expected || self.load()?.1.history.get(&a.generation) != Some(prior) {
            return Err(unavailable());
        }
        if self.load()?.1.authority.is_some() {
            return self.restore_reviewed(expected, prior);
        }
        self.switch(
            Some(expected),
            a.release.clone(),
            prior.configuration.clone(),
            Some(a.generation),
            None,
        )
    }
    fn switch(
        &self,
        expected: Option<i64>,
        release: Reference,
        configuration: String,
        restored_from: Option<i64>,
        publication: Option<publication::Switch>,
    ) -> Result<Reviewed> {
        let (rev, mut ledger) = self.load()?;
        if let Some(op) = &publication {
            match &ledger.authority {
                None if op.legacy.is_some() => {}
                Some(existing) if existing == &op.decision.target && op.legacy.is_none() => {}
                _ => return Err(unavailable()),
            }
        } else if ledger.authority.is_some() || self.host.publisher().is_some() {
            return Err(unavailable());
        }
        if ledger.history.keys().next_back().copied() != expected {
            return Err(Error("activation predecessor changed".into()));
        }
        if let Some((_, last)) = ledger.history.last_key_value() {
            let b = &last.activation.release.build;
            if b.repository != release.build.repository || b.root != release.build.root {
                return Err(unavailable());
            }
        }
        let generation = expected
            .unwrap_or_default()
            .checked_add(1)
            .ok_or_else(unavailable)?;
        let record = Reviewed {
            activation: Activation {
                workspace: self.workspace.clone(),
                release,
                generation,
                predecessor: expected,
                audit_id: agent360_core::telemetry::TraceContext::fresh().trace_id,
            },
            configuration,
            at_ms: unix_time_ms(),
            restored_from,
        };
        self.validate(&record)?;
        self.allow(Action::Promote)?;
        ledger.history.insert(generation, record.clone());
        if let Some(op) = publication {
            ledger.authority = Some(op.decision.target.clone());
            ledger.decisions.insert(generation, op.decision.clone());
            op.commit(self, rev, &ledger)?;
        } else {
            self.env.store.compare_exchange(
                SCOPE,
                &self.env.key,
                rev,
                serde_json::json!(ledger),
            )?;
        }
        Ok(record)
    }
    /// Lookup for a dispatcher. A missing historical record never falls forward.
    pub fn route(&self, root: &str) -> Result<Reviewed> {
        self.allow(Action::Read)?;
        self.allow(Action::Admit)?;
        let (_, ledger) = self.load()?;
        let r = ledger
            .roots
            .get(&git::digest(&root)?)
            .and_then(|n| ledger.history.get(n))
            .ok_or_else(unavailable)?;
        self.validate(r)?;
        Ok(r.clone())
    }
    /// Serialize first admission against activation, then route all continuations
    /// to the retained worker. Never create a new pin for a missing continuation.
    pub(crate) fn admit(&self, root: &str, pin: &RunPin, resuming: bool) -> Result<()> {
        self.allow(Action::Admit)?;
        let key = git::digest(&root)?;
        for _ in 0..8 {
            let (rev, mut ledger) = self.load()?;
            let saved = ledger.roots.get(&key);
            let r = match saved {
                Some(n) => ledger.history.get(n),
                None if !resuming => ledger.history.last_key_value().map(|(_, r)| r),
                None => None,
            }
            .ok_or_else(|| Error("release admission missing".into()))?;
            if !r.matches(pin) {
                return Err(Error("release drift: route to the pinned worker".into()));
            }
            self.validate(r)?;
            if saved.is_none() && !root.is_empty() {
                self.allow(Action::Admit)?;
                ledger.roots.insert(key.clone(), pin.generation);
                if let Err(error) = self.env.store.compare_exchange(
                    SCOPE,
                    &self.env.key,
                    rev,
                    serde_json::json!(ledger),
                ) {
                    if self.load()?.0 == rev {
                        return Err(error);
                    }
                    continue;
                }
            }
            return Ok(());
        }
        Err(Error("release admission busy".into()))
    }
}
impl Reviewed {
    pub(crate) fn matches(&self, p: &RunPin) -> bool {
        let a = &self.activation;
        p.reviewed
            && p.workspace == a.workspace
            && p.application == a.release.build.application
            && p.root.as_ref() == Some(&a.release.build.root)
            && p.repository.as_ref() == Some(&a.release.build.repository)
            && p.evidence.require_clean(&a.release.build).is_ok()
            && p.generation == a.generation
            && p.configuration == self.configuration
            && p.manifest == a.release.manifest
            && p.artifact == a.release.build.artifact
            && p.settings == a.release.settings
            && p.release_id == a.audit_id
    }
}
