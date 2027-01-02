//! Portable descriptors for Studio. Only declarative, operator-visible fields belong here.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Workspace {
    pub tenant: String,
    pub project: String,
    pub environment: String,
}
impl Default for Workspace {
    fn default() -> Self {
        Self {
            tenant: "local".into(),
            project: "default".into(),
            environment: "development".into(),
        }
    }
}
impl Workspace {
    pub fn scope(&self, application: &str) -> Result<String> {
        let fields = [
            self.tenant.as_str(),
            self.project.as_str(),
            self.environment.as_str(),
            application,
        ];
        if fields.iter().any(|v| v.trim().is_empty() || v.len() > 128) {
            return Err(Error("invalid catalog scope".into()));
        }
        serde_json::to_string(&fields).map_err(|_| Error("invalid catalog scope".into()))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Descriptor {
    pub kind: String,
    pub id: String,
    pub config: Value,
    pub schema: Value,
    pub references: Vec<String>,
}
impl Descriptor {
    pub fn key(&self) -> String {
        format!("{}/{}", self.kind, self.id)
    }
}
pub type Manifest = BTreeMap<String, Descriptor>;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    pub generation: i64,
    pub release: String,
    pub components: Manifest,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Draft {
    pub id: String,
    pub base: i64,
    pub key: String,
    pub config: Value,
    pub actor: String,
}
/// Include per-agent registrations but never shared tools, transports or providers.
pub fn owned_by_agent(key: &str, agent: &str) -> bool {
    match key.split_once('/') {
        Some(("agent" | "model" | "prompt" | "memory", id)) => id == agent,
        Some(("agent-tool" | "binding" | "surface-option", id)) => {
            serde_json::from_str::<[String; 2]>(id).is_ok_and(|pair| pair[0] == agent)
        }
        _ => false,
    }
}
pub mod git;

/// Snapshot and unpublished drafts observed in one legacy catalog transaction.
#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct LegacyCatalog {
    pub active: Option<Snapshot>,
    pub drafts: Vec<Draft>,
}

/// Atomically fence the legacy catalog and install its first publication ledger.
pub struct Cutover<'a> {
    pub scope: &'a str,
    pub baseline: &'a LegacyCatalog,
    pub ledger_key: &'a str,
    pub expected: Option<u64>,
    pub ledger: Value,
}
pub const REVIEWED_DEPLOYMENTS: &str = "reviewed-deployment-v1";

/// A history entry can identify the viewer's own publication without exposing other actors.
pub struct PublicationInfo {
    pub published_ms: i64,
    pub by_viewer: bool,
}

pub trait CatalogStore: Send + Sync {
    fn publications(
        &self,
        _scope: &str,
        _generations: &[i64],
        _viewer: &str,
    ) -> Result<BTreeMap<i64, PublicationInfo>> {
        Ok(BTreeMap::new())
    }

    fn legacy_drift(&self, _scope: &str) -> Result<bool> {
        Ok(false)
    }
    fn git_authority(&self, _scope: &str) -> Result<bool> {
        Ok(false)
    }
    fn legacy_catalog(&self, _scope: &str) -> Result<LegacyCatalog> {
        Err(git::drift())
    }
    fn cutover(&self, _operation: Cutover<'_>) -> Result<()> {
        Err(git::drift())
    }
    /// Repair derived rows from an independently authenticated copy.
    fn reindex_git(&self, _scope: &str, _candidate: &git::Verified) -> Result<()> {
        Err(git::drift())
    }
    /// Optional immutable catalog distinct from the mutable legacy generations.
    fn index_git(&self, _scope: &str, _candidate: &git::Verified) -> Result<()> {
        Err(Error("persistent Git index unavailable".into()))
    }
    fn read_git(&self, _scope: &str, _release: &git::Reference) -> Result<git::Verified> {
        Err(Error("persistent Git index unavailable".into()))
    }

    fn reconcile(&self, scope: &str, release: &str, definitions: &Manifest) -> Result<Snapshot>;
    fn snapshot(&self, scope: &str, generation: Option<i64>) -> Result<Option<Snapshot>>;
    fn agent_history(&self, _scope: &str, _agent: &str) -> Result<Vec<Snapshot>> {
        Err(Error("agent history unavailable".into()))
    }
    fn restore_agent(
        &self,
        _scope: &str,
        _base: i64,
        _agent: &str,
        _source: i64,
        _actor: &str,
    ) -> Result<Snapshot> {
        Err(Error("agent restore unavailable".into()))
    }
    fn history(&self, scope: &str, key: &str) -> Result<Vec<Value>>;
    fn save_draft(&self, scope: &str, draft: &Draft) -> Result<()>;
    fn draft(&self, scope: &str, id: &str) -> Result<Draft>;
    fn publish_many(&self, scope: &str, drafts: &[Draft], actor: &str) -> Result<Snapshot> {
        match drafts {
            [one] => self.publish(scope, one, actor),
            _ => Err(Error("atomic publication unavailable".into())),
        }
    }
    fn publish(&self, scope: &str, draft: &Draft, actor: &str) -> Result<Snapshot>;
}

#[derive(Clone, Default)]
pub struct ModelOverride {
    pub options: Option<crate::GenerationOptions>,
    pub model: String,
    pub input_schema: Value,
    pub output_schema: Value,
    pub text: String,
    pub calls: usize,
    pub disabled: Vec<String>,
}
impl std::fmt::Debug for ModelOverride {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ModelOverride(<redacted>)")
    }
}

/// Public registration metadata. Does not carry runtime configuration or authority.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComponentDescriptor {
    pub kind: RegistryKind,
    pub id: String,
    pub release: String,
    /// Graph revision for workflows, otherwise the application release.
    pub version: String,
    pub input_schema: Option<Value>,
    pub output_schema: Option<Value>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RegistryKind {
    Agent,
    Executor,
    Workflow,
    Tool,
}

impl RegistryKind {
    pub fn key(self, id: &str) -> String {
        let kind = match self {
            Self::Agent => "agent",
            Self::Executor => "executor",
            Self::Workflow => "workflow",
            Self::Tool => "tool",
        };
        format!("{kind}/{id}")
    }
}
