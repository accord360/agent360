//! Keep standalone keys unchanged. Shared stores get a disjoint namespace for
//! every runtime key, including third-party Slack and conversation scopes.
use super::StorageServices;
use agent360_application::Workspace;
use agent360_core::{
    Error, Result, RunRecord, RunStore, StateStore, StoreCaps, VersionedState,
    catalog::{CatalogStore, Draft, Manifest, PublicationInfo, Snapshot, git},
};
use serde_json::Value;
use std::sync::Arc;

enum Backend {
    Runs(Arc<dyn RunStore>),
    State(Arc<dyn StateStore>),
}
struct Scoped {
    scope: String,
    inner: Backend,
}
fn denied() -> Error {
    Error("storage scope unavailable".into())
}

impl StorageServices {
    pub fn in_workspace(self, workspace: &Workspace, application: &str) -> Result<Self> {
        let scope = workspace.scope(application)?;
        if workspace == &Workspace::default() {
            return Ok(self);
        }
        let wrap = |inner: Arc<dyn StateStore>| -> Arc<dyn StateStore> {
            Arc::new(Scoped {
                scope: scope.clone(),
                inner: Backend::State(inner),
            })
        };
        Ok(Self {
            conversation_store: self.conversation_store.map(wrap),
            memory_store: self.memory_store.map(wrap),
            slack_store: self.slack_store.map(wrap),
            tables: self.tables.map(wrap),
            artifacts: self.artifacts.map(wrap),
            run_store: Arc::new(Scoped {
                scope,
                inner: Backend::Runs(self.run_store),
            }),
            durable: self.durable,
        })
    }
}
impl Scoped {
    fn key(&self, key: &str) -> String {
        format!("a360:{}:{}:{}", self.scope.len(), self.scope, key)
    }
    fn runs(&self) -> Result<&dyn RunStore> {
        if let Backend::Runs(r) = &self.inner {
            Ok(r.as_ref())
        } else {
            Err(denied())
        }
    }
    fn state(&self) -> Option<&dyn StateStore> {
        match &self.inner {
            Backend::Runs(r) => r.state_store(),
            Backend::State(s) => Some(s.as_ref()),
        }
    }
    fn authorized(&self, scope: &str) -> Result<&dyn CatalogStore> {
        if scope != self.scope {
            return Err(denied());
        }
        self.state().and_then(|s| s.catalog()).ok_or_else(denied)
    }
}
impl RunStore for Scoped {
    fn state_store(&self) -> Option<&dyn StateStore> {
        self.state().map(|_| self as &dyn StateStore)
    }
    fn create(&self, mut run: RunRecord) -> Result<()> {
        run.id = self.key(&run.id);
        self.runs()?.create(run)
    }
    fn get(&self, id: &str) -> Result<RunRecord> {
        let key = self.key(id);
        let mut run = self.runs()?.get(&key)?;
        if run.id != key {
            return Err(denied());
        }
        run.id = id.to_owned();
        Ok(run)
    }
    fn save(&self, seq: u64, mut run: RunRecord) -> Result<()> {
        run.id = self.key(&run.id);
        self.runs()?.save(seq, run)
    }
}
impl StateStore for Scoped {
    fn capabilities(&self) -> StoreCaps {
        self.state().map(|s| s.capabilities()).unwrap_or_default()
    }
    fn catalog(&self) -> Option<&dyn CatalogStore> {
        self.state()?.catalog().map(|_| self as &dyn CatalogStore)
    }
    fn load(&self, scope: &str, key: &str) -> Result<Option<VersionedState>> {
        self.state().ok_or_else(denied)?.load(&self.key(scope), key)
    }
    fn list(&self, scope: &str) -> Result<Vec<(String, VersionedState)>> {
        self.state().ok_or_else(denied)?.list(&self.key(scope))
    }
    fn compare_exchange(
        &self,
        scope: &str,
        key: &str,
        revision: Option<u64>,
        value: Value,
    ) -> Result<u64> {
        self.state()
            .ok_or_else(denied)?
            .compare_exchange(&self.key(scope), key, revision, value)
    }
    fn commit_before(
        &self,
        scope: &str,
        key: &str,
        revision: u64,
        until: u64,
        value: Value,
    ) -> Result<u64> {
        self.state().ok_or_else(denied)?.commit_before(
            &self.key(scope),
            key,
            revision,
            until,
            value,
        )
    }
}
impl CatalogStore for Scoped {
    fn index_git(&self, s: &str, c: &git::Verified) -> Result<()> {
        self.authorized(s)?.index_git(s, c)
    }
    fn read_git(&self, s: &str, r: &git::Reference) -> Result<git::Verified> {
        self.authorized(s)?.read_git(s, r)
    }

    fn reconcile(&self, s: &str, release: &str, defs: &Manifest) -> Result<Snapshot> {
        self.authorized(s)?.reconcile(s, release, defs)
    }
    fn snapshot(&self, s: &str, g: Option<i64>) -> Result<Option<Snapshot>> {
        self.authorized(s)?.snapshot(s, g)
    }
    fn publications(
        &self,
        scope: &str,
        generations: &[i64],
        viewer: &str,
    ) -> Result<std::collections::BTreeMap<i64, PublicationInfo>> {
        self.authorized(scope)?
            .publications(scope, generations, viewer)
    }
    fn agent_history(&self, s: &str, a: &str) -> Result<Vec<Snapshot>> {
        self.authorized(s)?.agent_history(s, a)
    }
    fn restore_agent(&self, s: &str, b: i64, a: &str, v: i64, who: &str) -> Result<Snapshot> {
        self.authorized(s)?.restore_agent(s, b, a, v, who)
    }
    fn history(&self, s: &str, k: &str) -> Result<Vec<Value>> {
        self.authorized(s)?.history(s, k)
    }
    fn save_draft(&self, s: &str, d: &Draft) -> Result<()> {
        self.authorized(s)?.save_draft(s, d)
    }
    fn draft(&self, s: &str, k: &str) -> Result<Draft> {
        self.authorized(s)?.draft(s, k)
    }
    fn publish(&self, s: &str, d: &Draft, a: &str) -> Result<Snapshot> {
        self.authorized(s)?.publish(s, d, a)
    }
    fn publish_many(&self, s: &str, d: &[Draft], a: &str) -> Result<Snapshot> {
        self.authorized(s)?.publish_many(s, d, a)
    }
}
