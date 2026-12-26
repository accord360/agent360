//! Project-owned, portable storage and memory construction.
use crate::{AgentPolicy, Error, LongTermMemory, MemoryRunStore, Result, StorageCapabilities};
use serde_json::{Value, json};

/// The launcher only invokes this factory for an authorized offline launch.
/// Physical storage selection remains with the environment binding.
#[derive(Clone, Copy)]
pub struct ProjectStorage {
    pub id: &'static str,
    pub capabilities: StorageCapabilities,
    pub offline: fn() -> Result<MemoryRunStore>,
}
impl ProjectStorage {
    pub fn build_offline(&self) -> Result<MemoryRunStore> {
        (self.offline)()
    }
}

/// Agent history is independent of persistent writes and their retention.
pub struct ProjectMemory {
    pub(super) id: String,
    pub(super) storage: String,
    history: usize,
    thread: bool,
    persistence: Option<LongTermMemory>,
    pub(super) facts: Option<crate::knowledge::FactPolicy>,
    working: Option<crate::knowledge::WorkingPolicy>,
}
impl ProjectMemory {
    pub fn new(id: &str, storage: &str) -> Self {
        Self {
            id: id.into(),
            storage: storage.into(),
            history: 0,
            thread: false,
            persistence: None,
            facts: None,
            working: None,
        }
    }
    pub fn history(mut self, entries: usize) -> Self {
        self.history = entries;
        self
    }
    pub fn thread_scoped(mut self) -> Self {
        self.thread = true;
        self
    }
    pub fn working(mut self, policy: crate::knowledge::WorkingPolicy) -> Self {
        self.working = Some(policy);
        self
    }
    pub fn facts(mut self, policy: crate::knowledge::FactPolicy) -> Self {
        self.facts = Some(policy);
        self
    }
    pub fn persistent(mut self, policy: LongTermMemory) -> Self {
        self.persistence = Some(policy);
        self
    }
    pub(super) fn validate(&self, caps: StorageCapabilities) -> Result<()> {
        if let Some(facts) = &self.facts {
            facts.check()?;
            if facts.memory != self.id
                || self.persistence.is_some()
                || self.working.is_some()
                || !caps.memory
            {
                return Err(Error(format!(
                    "memory/{}: incompatible fact policy or unavailable store",
                    self.id
                )));
            }
        }
        if let Some(policy) = &self.working {
            policy.validate()?;
            if !caps.memory {
                return Err(Error("working memory requires a store".into()));
            }
        }
        if self.history == 0
            || !caps.conversations
            || self.persistence.as_ref().is_some_and(|m| {
                !caps.memory
                    || m.retention_seconds == 0
                    || m.retrieve_limit == 0
                    || m.retrieve_limit > m.max_entries
            })
        {
            return Err(Error(format!(
                "invalid history, retention or storage capabilities for memory-policy/{}",
                self.id
            )));
        }
        Ok(())
    }
    pub(super) fn apply(&self, policy: &mut AgentPolicy) {
        policy.short_term_messages = self.history;
        policy.thread_scoped_history |= self.thread;
        policy.execution.facts = self.facts.clone();
        policy.execution.working = self
            .facts
            .as_ref()
            .map(|p| p.working.clone())
            .or_else(|| self.working.clone());
        policy.long_term = self.persistence.clone();
    }
    pub(super) fn schema(&self) -> Value {
        let mut schema = json!({"type":"object","properties":{
            "working_retention_seconds":{"const":self.working.as_ref().map(|p|p.retention_seconds)},
            "semantic_limit":{"const":self.working.as_ref().and_then(|p|p.semantic.as_ref().map(|s|s.limit))},
            "history":{"const": self.history},"thread_scoped":{"const":self.thread},
            "write_after_reply":{"const":self.persistence.as_ref().is_some_and(|p|p.write_after_reply)},
            "retention_seconds":{"const":self.persistence.as_ref().map(|p|p.retention_seconds)},
            "max_entries":{"const":self.persistence.as_ref().map(|p|p.max_entries)},
            "retrieve_limit":{"const":self.persistence.as_ref().map(|p|p.retrieve_limit)}
        }});
        if let Some(p) = &self.facts {
            schema["properties"]["memory_tools"] = json!({"const":p.descriptor()});
        }
        schema
    }
}
