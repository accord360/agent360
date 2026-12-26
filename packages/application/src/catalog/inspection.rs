//! Source-free run metadata. Resolve paths from the exact immutable index only.
use super::*;
use git::{RunPin, drift};
use std::collections::BTreeMap;

type Revisions = BTreeMap<String, String>;
impl<S: RunStore> Application<'_, S> {
    pub(crate) fn index_graphs(&mut self) -> Result<()> {
        let Some(pin) = self.serving_release() else {
            return Ok(());
        };
        let mut defs = if let Some(view) = &self.settings.git_releases {
            self.read_build(&view.active.release)?
                .candidate()
                .components
                .clone()
        } else {
            self.definitions()
        };
        let mut revisions = Revisions::new();
        if !pin.reviewed
            && let Some(sources) = self.source_manifest()?
        {
            for (key, entry) in sources.entries {
                revisions.insert(key.clone(), git::digest(&(defs.get(&key), &entry))?);
                if let Some(d) = defs.get_mut(&key) {
                    d.references = entry.dependencies.into_iter().collect()
                }
            }
        }
        for (key, d) in &defs {
            if !revisions.contains_key(key) {
                revisions.insert(key.clone(), git::digest(d)?);
            }
        }
        let mut graphs = BTreeMap::new();
        for (key, d) in &defs {
            let Some(workflow) = key.strip_prefix("workflow/") else {
                continue;
            };
            let mut nodes = BTreeMap::new();
            let mut resources = Revisions::new();
            for dep in &d.references {
                if ["sandbox/", "workspace/", "table/"]
                    .iter()
                    .any(|p| dep.starts_with(p))
                    && let Some(r) = revisions.get(dep)
                {
                    resources.insert(dep.clone(), r.clone());
                }
            }
            for (edge, node) in defs.iter().filter(|(_, n)| n.kind == "step") {
                let Ok([owner, id]) = serde_json::from_str::<[String; 2]>(&node.id) else {
                    continue;
                };
                if owner != workflow {
                    continue;
                }
                let mut targets = Revisions::new();
                for t in &node.references {
                    if (t.starts_with("step-definition/") || t.starts_with("agent/"))
                        && let Some(revision) = revisions.get(t)
                    {
                        targets.insert(t.clone(), revision.clone());
                    }
                }
                let inline = !targets.keys().any(|k| k.starts_with("step-definition/"));
                nodes.insert(id,json!({"placement":edge,"revision":revisions[edge],"targets":targets,"inline":inline}));
            }
            graphs.insert(workflow.to_owned(),json!({"workflow":key,"revision":revisions[key],"nodes":nodes,"resources":resources}));
        }
        self.release_graphs = graphs;
        Ok(())
    }
    pub(crate) fn bind_graph(&self, key: &str, context: &mut Invocation) {
        context.release_graph = self.release_graphs.get(key).cloned();
    }

    fn historical_sources(
        &self,
        caller: &VerifiedCaller,
        pin: &RunPin,
        usage: &Value,
    ) -> Result<Value> {
        let host = self.settings.release_host.as_ref().ok_or_else(drift)?;
        let reference = git::Reference {
            build: git::Build {
                application: pin.application.clone(),
                repository: pin.repository.clone().ok_or_else(drift)?,
                root: pin.root.clone().ok_or_else(drift)?,
                commit: pin.evidence.commit.clone().ok_or_else(drift)?,
                artifact: pin.artifact.clone(),
            },
            manifest: pin.manifest.clone(),
            settings: pin.settings.clone(),
        };
        let permits = |grant: git::Read<'_>| host.source(caller.id(), grant);
        if !pin.reviewed || !permits(git::Read::Release(self.workspace(), &reference)) {
            return Err(drift());
        }
        let index = self.read_build(&reference)?;
        let mut files = BTreeMap::new();
        let mut attach = |k: &str, revision: &Value| -> Result<()> {
            if !permits(git::Read::Component(k)) || revision != &index.revision(k)? {
                return Ok(());
            }
            let paths: Vec<_> = index.candidate().membership.sources[k]
                .iter()
                .filter(|f| {
                    permits(git::Read::Source(&f.path))
                        && f.owners
                            .iter()
                            .all(|owner| permits(git::Read::Component(owner)))
                })
                .map(|f| &f.path)
                .collect();
            if !paths.is_empty() {
                files.insert(k.to_owned(), paths);
            }
            Ok(())
        };
        if let Some(k) = usage["workflow"].as_str() {
            attach(k, &usage["revision"])?;
        }
        for node in usage["nodes"]
            .as_object()
            .into_iter()
            .flat_map(|nodes| nodes.values())
        {
            if let Some(key) = node["placement"].as_str() {
                attach(key, &node["revision"])?;
            }
            for (k, r) in node["targets"].as_object().into_iter().flatten() {
                attach(k, r)?
            }
        }
        for (k, r) in usage["resources"].as_object().into_iter().flatten() {
            attach(k, r)?
        }
        Ok(json!(files))
    }

    pub(super) fn release_detail(&self, run: &crate::GraphRun, caller: &VerifiedCaller) -> Value {
        let Some(pin) =
            run.context.release_pin.as_ref().filter(|p| {
                p.workspace == self.workspace && p.application == self.application_name()
            })
        else {
            return json!({"status":"unknown"});
        };
        let mut usage = run.context.release_graph.clone().unwrap_or_default();
        if let Some(nodes) = usage["nodes"].as_object_mut() {
            nodes.retain(|id, _| run.steps.values().any(|s| &s.node == id));
        }
        let sources = self.historical_sources(caller, pin, &usage).ok();
        let active = match self.project_environment(){
            Ok(Some(env)) => env.active().ok().flatten().map(|r| {
                let a=&r.activation;
                json!({
                    "release_id":a.audit_id, "generation":a.generation, "commit":a.release.build.commit,
                    "worker":if self.serving_release().is_some_and(|p| p.release_id!=a.audit_id) {
                        "retained"
                    } else if self.release_ready().is_err() { "blocked" } else { "ready" }
                })
            }),
            Ok(None)=>self.serving_release().map(|p|json!({
                "release_id":p.release_id,"generation":p.generation,"commit":p.evidence.commit,
                "worker": "local", "state": p.evidence.state
            })),
            Err(_)=>None,
        };
        json!({
            "status":"recorded","execution_id":pin.execution_id(&run.id).ok(),
            "recorded":pin,"active":active,"graph":usage,"sources":sources
        })
    }

    /// Preserve the existing inspect payload and add a safe, separately scoped projection.
    pub fn inspect_document(&self, id: &str, caller: &VerifiedCaller) -> Result<Value> {
        let run = self.inspect_run(id, caller)?;
        let mut result = json!(run);
        result["execution"] = self.release_detail(&run, caller);
        Ok(result)
    }
}
