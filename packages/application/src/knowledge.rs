//! Scoped working facts and an exact reference index for bounded projects.
use crate::{Error, Result};
use agent360_core::{StateStore, unix_time_ms};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
    Edit,
    Delete,
    Derive,
    Index,
}
#[derive(Serialize, Deserialize)]
struct Fact {
    thread: String,
    text: String,
    expires: u64,
    rev: u64,
    derived: BTreeSet<String>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Chunk {
    pub text: String,
    pub embedding: Vec<f32>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Document {
    pub source_revision: u64,
    pub chunker: String,
    pub embedding_version: String,
    pub chunks: Vec<Chunk>,
}
#[derive(Serialize, Deserialize, Default)]
struct State {
    facts: BTreeMap<String, Fact>,
    summaries: BTreeMap<String, Summary>,
    documents: BTreeMap<String, Document>,
}
#[derive(Serialize, Deserialize)]
struct Summary {
    sources: BTreeMap<String, u64>,
    text: String,
}
pub struct Compaction {
    scope: String,
    thread: String,
    sources: BTreeMap<String, u64>,
    pub inputs: Vec<String>,
}
#[derive(Debug)]
pub struct Citation {
    pub source: String,
    pub revision: u64,
    pub chunk: usize,
    pub excerpt: String,
    pub distance: f64,
}
fn invalid() -> Error {
    Error("knowledge operation unavailable".into())
}
pub struct Knowledge<'a> {
    store: &'a dyn StateStore,
    scope: String,
    dimension: usize,
    embedding: &'a str,
    allow: &'a dyn Fn(Access, &str, &str) -> bool,
}
fn vector(data: &[f32], dim: usize) -> bool {
    data.len() == dim && data.iter().all(|x| x.is_finite())
}
fn bounded(s: &str, n: usize) -> bool {
    !s.trim().is_empty() && s.len() <= n
}
impl<'a> Knowledge<'a> {
    /// Bind one verified principal, resource and ACL provider for this handle.
    pub fn new(
        store: &'a dyn StateStore,
        tenant: &str,
        resource: &str,
        embedding: &'a str,
        dimension: usize,
        allow: &'a dyn Fn(Access, &str, &str) -> bool,
    ) -> Result<Self> {
        if ![tenant, resource, embedding]
            .iter()
            .all(|s| bounded(s, 128))
            || !(1..=4096).contains(&dimension)
        {
            return Err(invalid());
        }
        Ok(Self {
            store,
            scope: serde_json::to_string(&("knowledge-v1", tenant, resource))
                .map_err(|_| invalid())?,
            dimension,
            embedding,
            allow,
        })
    }
    fn read(&self) -> Result<(Option<u64>, State)> {
        match self.store.load(&self.scope, "state")? {
            Some(r) => Ok((
                Some(r.revision),
                serde_json::from_value(r.value).map_err(|_| invalid())?,
            )),
            None => Ok((None, State::default())),
        }
    }
    fn update(&self, change: impl FnOnce(&mut State, u64) -> Result<()>) -> Result<u64> {
        let (rev, mut state) = self.read()?;
        change(&mut state, rev.unwrap_or(0) + 1)?;
        let value = serde_json::to_value(state).map_err(|_| invalid())?;
        if value.to_string().len() > 8 * 1024 * 1024 {
            return Err(invalid());
        }
        self.store
            .compare_exchange(&self.scope, "state", rev, value)
    }
    fn can(&self, a: Access, thread: &str, id: &str) -> bool {
        bounded(thread, 128) && bounded(id, 128) && (self.allow)(a, thread, id)
    }
    pub fn write(
        &self,
        thread: &str,
        id: &str,
        text: &str,
        expires: u64,
        expected: Option<u64>,
    ) -> Result<u64> {
        self.update(|s, rev| {
            let current = s.facts.get(id);
            if !self.can(
                if current.is_some() {
                    Access::Edit
                } else {
                    Access::Write
                },
                thread,
                id,
            ) || current.map(|f| f.rev) != expected
                || current.is_some_and(|f| f.thread != thread || f.expires <= unix_time_ms())
                || !bounded(text, 4096)
                || expires <= unix_time_ms()
            {
                return Err(invalid());
            }
            s.summaries.retain(|_, v| !v.sources.contains_key(id));
            s.facts.insert(
                id.into(),
                Fact {
                    thread: thread.into(),
                    text: text.into(),
                    expires,
                    rev,
                    derived: BTreeSet::new(),
                },
            );
            Ok(())
        })
    }
    pub fn derive(&self, thread: &str, child: &str, id: &str) -> Result<u64> {
        self.update(|s, _| {
            let f = s.facts.get_mut(id).ok_or_else(invalid)?;
            if f.thread != thread
                || f.expires <= unix_time_ms()
                || !self.can(Access::Derive, thread, id)
                || !self.can(Access::Write, child, id)
            {
                return Err(invalid());
            }
            f.derived.insert(child.into());
            Ok(())
        })
    }
    pub fn delete(&self, thread: &str, id: &str) -> Result<u64> {
        self.update(|s, _| {
            if !self.can(Access::Delete, thread, id)
                || s.facts.get(id).is_none_or(|f| f.thread != thread)
            {
                return Err(invalid());
            }
            s.facts.remove(id);
            s.summaries.retain(|_, v| !v.sources.contains_key(id));
            Ok(())
        })
    }
    fn visible(&self, f: &Fact, thread: &str, id: &str) -> bool {
        f.expires > unix_time_ms()
            && (f.thread == thread || f.derived.contains(thread))
            && self.can(Access::Read, thread, id)
            && self.can(Access::Read, &f.thread, id)
    }
    pub fn recall(&self, thread: &str, budget: usize) -> Result<Compaction> {
        let (_, state) = self.read()?;
        let mut left = budget.min(32768);
        let mut sources = BTreeMap::new();
        let mut inputs = vec![];
        for (id, f) in state.facts {
            if self.visible(&f, thread, &id) && f.text.len() <= left {
                left -= f.text.len();
                sources.insert(id, f.rev);
                inputs.push(f.text)
            }
        }
        Ok(Compaction {
            scope: self.scope.clone(),
            thread: thread.into(),
            sources,
            inputs,
        })
    }
    fn current(&self, s: &State, thread: &str, sources: &BTreeMap<String, u64>) -> bool {
        !sources.is_empty()
            && sources.iter().all(|(id, rev)| {
                s.facts
                    .get(id)
                    .is_some_and(|f| f.rev == *rev && self.visible(f, thread, id))
            })
    }
    pub fn compact(&self, plan: Compaction, summary: &str) -> Result<u64> {
        self.update(|s, _| {
            if self.scope != plan.scope
                || !self.can(Access::Write, &plan.thread, "summary")
                || !bounded(summary, 2048)
                || !self.current(s, &plan.thread, &plan.sources)
            {
                return Err(invalid());
            }
            s.summaries.insert(
                plan.thread,
                Summary {
                    sources: plan.sources,
                    text: summary.into(),
                },
            );
            Ok(())
        })
    }
    pub fn summary(&self, thread: &str) -> Result<Option<String>> {
        let (_, s) = self.read()?;
        Ok(s.summaries
            .get(thread)
            .filter(|v| {
                self.can(Access::Read, thread, "summary") && self.current(&s, thread, &v.sources)
            })
            .map(|v| v.text.clone()))
    }
    pub fn index(&self, source: &str, doc: Document) -> Result<u64> {
        if doc.embedding_version != self.embedding
            || !bounded(&doc.chunker, 128)
            || doc.source_revision == 0
            || doc.chunks.is_empty()
            || doc.chunks.len() > 1024
            || doc
                .chunks
                .iter()
                .any(|c| !bounded(&c.text, 4096) || !vector(&c.embedding, self.dimension))
        {
            return Err(invalid());
        }
        self.update(|s, _| {
            if !self.can(Access::Index, "documents", source)
                || s.documents
                    .get(source)
                    .is_some_and(|v| v.source_revision >= doc.source_revision)
            {
                return Err(invalid());
            }
            s.documents.insert(source.into(), doc);
            Ok(())
        })
    }
    pub fn retrieve(&self, query: &[f32], k: usize, budget: usize) -> Result<Vec<Citation>> {
        if !vector(query, self.dimension) || !(1..=100).contains(&k) {
            return Err(invalid());
        }
        let mut hits = vec![];
        for (id, doc) in self.read()?.1.documents {
            if !self.can(Access::Read, "documents", &id) || doc.embedding_version != self.embedding
            {
                continue;
            }
            for (chunk, c) in doc.chunks.into_iter().enumerate() {
                if !vector(&c.embedding, self.dimension) {
                    return Err(invalid());
                }
                let distance = c
                    .embedding
                    .iter()
                    .zip(query)
                    .map(|(&a, &b)| (f64::from(a) - f64::from(b)).powi(2))
                    .sum();
                hits.push(Citation {
                    distance,
                    source: id.clone(),
                    revision: doc.source_revision,
                    chunk,
                    excerpt: c.text,
                });
            }
        }
        hits.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        let mut left = budget.min(32768);
        Ok(hits
            .into_iter()
            .filter(|h| {
                if h.excerpt.len() > left || !self.can(Access::Read, "documents", &h.source) {
                    return false;
                }
                left -= h.excerpt.len();
                true
            })
            .take(k)
            .collect())
    }
}
