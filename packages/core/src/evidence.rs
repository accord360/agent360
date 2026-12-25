//! Host-supplied evidence for an exact operation. No URLs, headers or credentials.
use crate::{Error, EvidenceEnvironment, Result};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Role {
    Chat,
    Embedding,
    WorkflowCheckpoint,
    VectorSearch,
    Retrieval,
    Streaming,
    ToolCall,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Binding {
    pub adapter: String,
    pub version: String,
    pub target: String,
    pub protocol: String,
    pub role: Role,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    Declared,
    Preview,
    Unsupported,
    Unknown,
    Tested(EvidenceEnvironment),
}
#[derive(Clone, Debug)]
pub struct Evidence {
    pub binding: Binding,
    pub suite: String,
    pub environment: EvidenceEnvironment,
    pub passed: bool,
}
#[derive(Clone, Debug)]
pub struct Descriptor {
    pub binding: Binding,
    pub max_items: usize,
    pub cancellation: bool,
    pub support: Support,
}
#[derive(Default)]
pub struct Catalog {
    operations: BTreeMap<Binding, Descriptor>,
    history: Vec<Evidence>,
}
fn identifier(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:/".contains(&b))
        && !s.contains("://")
}
impl Catalog {
    pub fn register(&mut self, d: Descriptor) -> Result<()> {
        let b = &d.binding;
        if matches!(d.support, Support::Tested(_))
            || d.max_items == 0
            || ![&b.adapter, &b.version, &b.target, &b.protocol]
                .iter()
                .all(|s| identifier(s))
            || self.operations.contains_key(b)
        {
            return Err(Error("invalid or duplicate adapter declaration".into()));
        }
        self.operations.insert(b.clone(), d);
        Ok(())
    }
    /// The trusted host supplies test results, never a remote client's claims.
    pub fn record(&mut self, result: Evidence) -> Result<()> {
        if !self.operations.contains_key(&result.binding) || !identifier(&result.suite) {
            return Err(Error("invalid adapter evidence".into()));
        }
        self.history.push(result);
        Ok(())
    }
    pub fn scoped<'a>(&'a self, granted: &'a BTreeSet<Binding>) -> Discovery<'a> {
        Discovery {
            catalog: self,
            granted,
        }
    }
}
pub struct Discovery<'a> {
    catalog: &'a Catalog,
    granted: &'a BTreeSet<Binding>,
}
impl Discovery<'_> {
    pub fn evidence<'a>(&'a self, b: &'a Binding) -> impl Iterator<Item = &'a Evidence> {
        self.catalog
            .history
            .iter()
            .filter(move |e| self.granted.contains(b) && e.binding == *b)
    }
    pub fn describe(&self, b: &Binding, environment: EvidenceEnvironment) -> Option<Descriptor> {
        if !self.granted.contains(b) {
            return None;
        }
        let mut d = self.catalog.operations.get(b)?.clone();
        if d.support == Support::Declared
            && let Some(e) = self
                .evidence(b)
                .filter(|e| e.environment == environment)
                .last()
        {
            d.support = if e.passed {
                Support::Tested(environment)
            } else {
                Support::Unknown
            };
        }
        Some(d)
    }
    pub fn require(
        &self,
        b: &Binding,
        environment: EvidenceEnvironment,
        items: usize,
    ) -> Result<Descriptor> {
        self.describe(b, environment)
            .filter(|d| d.support == Support::Tested(environment) && items <= d.max_items)
            .ok_or_else(|| Error("operation unsupported or unverified".into()))
    }
}
