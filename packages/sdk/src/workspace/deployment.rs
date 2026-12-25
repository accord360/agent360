//! Immutable storage receipts for release hosts. Reuse the release store's
//! optimistic promotion and run pin instead of maintaining another active pointer.
use super::digest;
use crate::{
    Error, Result, StateStore, StoragePlan, StorageServices, StoreBinding, Workspace,
    releases::{Action, Artifact, Environment},
};
use serde_json::json;
use std::collections::BTreeMap;

fn denied() -> Error {
    Error("storage release unavailable or incompatible".into())
}

/// Environment-owned identity. Allocate a new generation whenever the underlying
/// store changes. Never use a DSN, file path, or credential as this identity.
pub struct DeploymentBinding<'a> {
    pub generation: u64,
    pub adapter: StoreBinding<'a>,
}

pub struct StorageTarget<'a> {
    pub workspace: &'a Workspace,
    pub application: &'a str,
    pub authorize: &'a dyn Fn(Action) -> bool,
}

pub struct StagedStorage {
    scope: String,
    receipt: String,
    services: StorageServices,
    retention: u64,
}
/// Both directions of a change require explicit host-verified evidence.
pub struct TransitionReview<'a> {
    pub previous: &'a str,
    pub next: &'a str,
    pub migration: &'a str,
    pub recovery: &'a str,
}

impl StorageTarget<'_> {
    /// The metadata backend belongs to the host and is independent of any
    /// particular data binding, so switching data stores preserves run pins.
    fn environment<'a>(&'a self, metadata: &'a dyn StateStore) -> Result<Environment<'a>> {
        let scope = self.workspace.scope(self.application)?;
        Environment::open(
            metadata,
            &self.workspace.tenant,
            self.application,
            &scope,
            self.authorize,
        )
    }
    pub fn stage(
        &self,
        mut plan: StoragePlan,
        bindings: BTreeMap<&str, DeploymentBinding<'_>>,
    ) -> Result<StagedStorage> {
        if !(self.authorize)(Action::Read) {
            return Err(denied());
        }
        let scope = self.workspace.scope(self.application)?;
        let mut resolved = BTreeMap::new();
        let mut identities = BTreeMap::new();
        for (id, value) in bindings {
            if value.generation == 0 {
                return Err(denied());
            }
            identities.insert(id, (value.generation, value.adapter.adapter()));
            resolved.insert(id, value.adapter);
        }
        plan.require_durable = true;
        let policy = digest(&plan.schema()?.to_string());
        let receipt =
            json!({"scope":digest(&scope),"policy":policy,"bindings":identities}).to_string();
        let services = plan
            .activate(resolved, false)?
            .in_workspace(self.workspace, self.application)?;
        Ok(StagedStorage {
            scope,
            receipt,
            services,
            retention: plan.artifact_retention_seconds,
        })
    }

    pub fn promote(
        &self,
        metadata: &dyn StateStore,
        staged: &StagedStorage,
        mut artifact: Artifact,
        transition: Option<TransitionReview<'_>>,
        verify: impl FnOnce(&Artifact, Option<&TransitionReview<'_>>) -> bool,
    ) -> Result<u64> {
        if self.workspace.scope(self.application)? != staged.scope {
            return Err(denied());
        }
        let env = self.environment(metadata)?;
        let expected = env.revision()?;
        if let Some(active) = env.active()? {
            let old = active.definitions.get("storage").ok_or_else(denied)?;
            if old != &staged.receipt
                && !transition.as_ref().is_some_and(|r| {
                    r.previous == old
                        && r.next == staged.receipt
                        && !r.migration.trim().is_empty()
                        && !r.recovery.trim().is_empty()
                })
            {
                return Err(denied());
            }
        }
        if artifact
            .definitions
            .insert("storage".into(), staged.receipt.clone())
            .is_some()
        {
            return Err(denied());
        }
        env.promote(expected, artifact, |a| verify(a, transition.as_ref()))
    }

    /// Check today's grant as well as the original binding, even on retries.
    pub fn resolve<'a>(
        &self,
        metadata: &dyn StateStore,
        staged: &'a StagedStorage,
        run: &str,
    ) -> Result<&'a StorageServices> {
        if !(self.authorize)(Action::Admit)
            || self.workspace.scope(self.application)? != staged.scope
        {
            return Err(denied());
        }
        self.environment(metadata)?.resolve_checked(run, |v| {
            v.definitions.get("storage") == Some(&staged.receipt)
        })?;
        Ok(&staged.services)
    }
}
impl StagedStorage {
    pub fn receipt(&self) -> &str {
        &self.receipt
    }
    pub fn artifact_retention_seconds(&self) -> u64 {
        self.retention
    }
}
