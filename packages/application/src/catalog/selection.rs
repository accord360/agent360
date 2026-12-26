//! Read-only host selection. No pointer mutation or recovery from the latest import.
use super::*;
use git::{Activation, Reference, Verified, drift};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct GitReleases {
    pub active: Activation,
    pub candidate: Option<Reference>,
    /// Authoritative prior activations supplied from the deployment store.
    pub history: BTreeMap<i64, Activation>,
}
impl GitReleases {
    fn record(&self, generation: i64) -> Result<&Activation> {
        if generation == self.active.generation {
            Ok(&self.active)
        } else {
            self.history.get(&generation).ok_or_else(drift)
        }
    }
    fn same_project(&self, r: &Reference) -> bool {
        let b = &self.active.release.build;
        r.build.application == b.application
            && r.build.root == b.root
            && r.build.repository == b.repository
    }
}

impl<S: RunStore> Application<'_, S> {
    pub fn git_linked(&self) -> bool {
        self.settings.linked_sources || self.settings.git_releases.is_some()
    }
    pub(super) fn check_writable(&self) -> Result<()> {
        if self.git_linked() {
            return Err(Error("linked settings require Git review".into()));
        }
        Ok(())
    }
    pub(super) fn read_build(&self, reference: &Reference) -> Result<Verified> {
        if !self
            .settings
            .git_releases
            .as_ref()
            .is_some_and(|view| view.same_project(reference))
        {
            return Err(drift());
        }
        let index = if let Some(host) = &self.settings.release_host {
            host.catalog(self.workspace(), reference)?
        } else {
            self.persistent_catalog()?
                .read_git(&self.scope()?, reference)?
        };
        if index.candidate().reference()? != *reference {
            return Err(drift());
        }
        Ok(index)
    }
    pub(super) fn check_active(&self, view: &GitReleases) -> Result<()> {
        view.active
            .validate(self.workspace(), self.application_name())?;
        for (generation, record) in &view.history {
            if *generation != record.generation
                || *generation >= view.active.generation
                || !view.same_project(&record.release)
            {
                return Err(drift());
            }
            record.validate(self.workspace(), self.application_name())?;
        }
        let expected = &view.active.release;
        self.git_candidate(expected.build.clone())?
            .verify(expected)?;
        self.read_build(expected)?;
        Ok(())
    }
    /// Historical records are for inspection. Never run an old generation on a
    /// different executable just because the deployment host can read its index.
    pub(super) fn selected(&self, view: &GitReleases, generation: Option<i64>) -> Result<Snapshot> {
        let active = &view.active;
        if generation.is_some_and(|g| g != active.generation) {
            return Err(drift());
        }
        self.read_build(&active.release)?;
        Ok(Snapshot {
            generation: active.generation,
            release: self.settings.release.clone(),
            components: self.definitions(),
        })
    }

    pub(super) fn reviewed_history(
        &self,
        view: &GitReleases,
        agent: &str,
    ) -> Result<Vec<Snapshot>> {
        view.history
            .values()
            .chain([&view.active])
            .rev()
            .map(|record| {
                let index = self.read_build(&record.release)?;
                let components = index
                    .candidate()
                    .components
                    .iter()
                    .filter(|(k, _)| owned_by_agent(k, agent))
                    .map(|(k, d)| (k.clone(), d.clone()))
                    .collect();
                Ok(Snapshot {
                    components,
                    generation: record.generation,
                    release: record.release.build.commit.clone(),
                })
            })
            .collect()
    }

    /// Only expose after the administrator has been authorized to see this field.
    pub fn reviewed_values(&self, key: &str) -> Result<Value> {
        let Some(view) = &self.settings.git_releases else {
            if !self.git_linked() {
                return Ok(Value::Null);
            }
            let drift = if let Some(store) = self.catalog() {
                store
                    .snapshot(&self.scope()?, None)?
                    .is_some_and(|row| row.components != self.definitions())
            } else {
                false
            };
            let effective = key
                .strip_prefix("agent/")
                .and_then(|id| self.settings.call_ceilings.get(id))
                .filter(|ceiling| {
                    self.source_configuration(key)
                        .and_then(|v| v["max_model_calls"].as_u64())
                        .is_some_and(|v| v > **ceiling as u64)
                });
            return Ok(
                json!({"status":if self.catalog().is_some(){"local"}else{"read-only"},"drift":drift,"effective_limit":effective}),
            );
        };
        let active = self.read_build(&view.active.release)?;
        let details = |index: &Verified, r: &Reference| -> Result<Value> {
            let Some(d) = index.descriptor(key) else {
                return Ok(json!({"commit":r.build.commit,"removed":true}));
            };
            Ok(
                json!({"commit":r.build.commit,"revision":index.revision(key)?,"config":d.config,"fields":d.schema["fields"]}),
            )
        };
        let candidate = match &view.candidate {
            None => Value::Null,
            Some(r) => match self.read_build(r) {
                Ok(index) => details(&index, r)?,
                Err(_) => json!({"unavailable":true}),
            },
        };
        let reviewed = active.descriptor(key).ok_or_else(drift)?;
        let mut now = details(&active, &view.active.release)?;
        if reviewed.kind == "agent"
            && let Some(ceiling) = self.settings.call_ceilings.get(&reviewed.id)
            && reviewed.config["max_model_calls"]
                .as_u64()
                .is_some_and(|v| v > *ceiling as u64)
        {
            now["effective_limit"] = json!(ceiling);
        }
        // A disagreeing legacy record or damaged derived index must never
        // become a fallback source. The verified retained worker stays authoritative.
        let drift = if let Some(db) = self.catalog() {
            let scope = self.scope()?;
            db.git_authority(&scope)?
                && (db.legacy_drift(&scope)? || db.read_git(&scope, &view.active.release).is_err())
        } else {
            false
        };
        Ok(json!({"status":"verified","active":now,"candidate":candidate,"drift":drift}))
    }
    /// Read a retained run's own generation, after authorizing inspection of the run.
    pub fn pinned_settings(&self, generation: i64) -> Result<Value> {
        let Some(view) = &self.settings.git_releases else {
            return Ok(Value::Null);
        };
        let release = &view.record(generation)?.release;
        let build = self.read_build(release)?;
        let limits: BTreeMap<_, _> = build
            .candidate()
            .components
            .values()
            .filter(|d| d.kind == "agent")
            .map(|d| (&d.id, &d.config["max_model_calls"]))
            .collect();
        Ok(json!({"commit":release.build.commit,"settings":release.settings,"limits":limits}))
    }
}
