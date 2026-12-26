//! Privileged migration comparison. A preview never writes or rebases a draft.
use super::*;
use agent360_core::catalog::{Cutover, LegacyCatalog};
use serde_json::{Value, json};

/// Live host observation. Every required replica must report this build and
/// destination configuration. A resource revision is eligible only after the
/// operator has checked current grants, migration and retention compatibility.
#[derive(Clone, Default)]
pub struct Readiness {
    pub replicas: BTreeMap<String, String>,
    pub resources: BTreeMap<String, String>,
}
impl Readiness {
    pub fn required(index: &Verified) -> Result<BTreeMap<String, String>> {
        let mut result = BTreeMap::new();
        for d in index
            .candidate()
            .components
            .values()
            .filter(|d| d.kind == "workflow")
        {
            for key in &d.references {
                if matches!(
                    key.split('/').next(),
                    Some("table" | "workspace" | "sandbox")
                ) {
                    result.insert(key.clone(), index.revision(key)?);
                }
            }
        }
        Ok(result)
    }
    pub fn fingerprint(r: &Reference, configuration: &str) -> Result<String> {
        git::digest(&(r, configuration))
    }
    fn check(&self, index: &Verified, r: &Reference, configuration: &str) -> Result<()> {
        let fingerprint = Self::fingerprint(r, configuration)?;
        if index.candidate().reference()? != *r
            || self.replicas.is_empty()
            || self
                .replicas
                .iter()
                .any(|(k, v)| !name(k) || v != &fingerprint)
            || self.resources != Self::required(index)?
        {
            return Err(git::drift());
        }
        Ok(())
    }
}

/// Trusted control-plane adapter. Authenticate the caller, protected-ref
/// observation and builder out of band. Never deserialize these from Studio.
pub trait Publisher: Send + Sync {
    fn actor(&self) -> &str;
    fn target(&self) -> Result<Target>;
    fn integration(&self, commit: &str) -> Result<Integration>;
    fn receipt(&self, release: &Reference) -> Result<BuildReceipt>;
    fn artifact(&self, release: &Reference) -> Result<Box<dyn Read>>;
    /// Verify preflight on the destination, including all required replicas,
    /// resource permissions, pending continuations and schema compatibility.
    /// This operation must never perform migrations.
    fn ready(&self, release: &Reference, configuration: &str) -> Result<Readiness>;
    /// Original mapping from the old installation, keyed by component.
    fn legacy_owners(&self) -> Result<BTreeMap<String, BTreeSet<String>>>;
    /// May this operator inspect the full public definition and (if present)
    /// this private draft? Denied entries still prevent cutover.
    fn inspect(&self, key: &str, draft_actor: Option<&str>) -> bool;
}

#[derive(Serialize)]
pub struct Difference {
    pub id: String,
    pub key: String,
    pub origin: String,
    pub base: Option<i64>,
    pub existing: Value,
    pub reviewed: Value,
}

#[derive(Serialize)]
pub struct Comparison {
    pub generation: Option<i64>,
    pub differences: Vec<Difference>,
    pub hidden: usize,
    pub revision: String,
}
impl Comparison {
    /// Export to the authorized editor as proposed values. The next comparison
    /// must independently verify the new reviewed build before publication.
    pub fn export(&self, id: &str) -> Result<&Difference> {
        self.differences
            .iter()
            .find(|d| d.id == id)
            .ok_or_else(unavailable)
    }
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Resolution {
    pub revision: String,
    pub discard: BTreeSet<String>,
}
struct Preview<'a> {
    comparison: Comparison,
    publisher: &'a dyn Publisher,
}
impl Preview<'_> {
    fn compare(
        &mut self,
        key: &str,
        origin: &str,
        base: Option<i64>,
        actor: Option<&str>,
        existing: Value,
        reviewed: Value,
    ) -> Result<()> {
        if existing == reviewed {
            return Ok(());
        }
        if !self.publisher.inspect(key, actor) {
            self.comparison.hidden += 1;
            return Ok(());
        }
        let id = git::digest(&(
            &self.comparison.revision,
            key,
            origin,
            base,
            &existing,
            &reviewed,
        ))?;
        self.comparison.differences.push(Difference {
            id,
            key: key.into(),
            origin: origin.into(),
            base,
            existing,
            reviewed,
        });
        Ok(())
    }
}
fn compare(
    p: &dyn Publisher,
    target: &Target,
    legacy: &LegacyCatalog,
    index: &Verified,
) -> Result<Comparison> {
    let c = index.candidate();
    let owners = p.legacy_owners()?;
    let generation = legacy.active.as_ref().map(|s| s.generation);
    let mut view = Preview {
        publisher: p,
        comparison: Comparison {
            generation,
            differences: vec![],
            hidden: 0,
            revision: git::digest(&(target, legacy, &owners, c.reference()?))?,
        },
    };
    if let Some(snapshot) = &legacy.active {
        for (key, d) in &snapshot.components {
            let new = c.components.get(key);
            view.compare(
                key,
                "catalog",
                generation,
                None,
                json!(d.config),
                json!(new.map(|x| &x.config)),
            )?;
            if matches!(d.kind.as_str(), "workflow" | "table" | "data-table") {
                view.compare(
                    key,
                    "dependencies",
                    generation,
                    None,
                    json!(d.references),
                    json!(new.map(|x| &x.references)),
                )?;
                if let Some(contract) = new.and_then(|x| x.schema.get("contract")) {
                    view.compare(
                        key,
                        "contract",
                        generation,
                        None,
                        d.schema.clone(),
                        contract.clone(),
                    )?;
                }
            }
        }
    }
    for (key, paths) in owners {
        let new = c
            .membership
            .sources
            .get(&key)
            .map(|files| files.iter().map(|f| &f.path).collect::<BTreeSet<_>>());
        view.compare(
            &key,
            "ownership",
            generation,
            None,
            json!(paths),
            json!(new),
        )?;
    }
    for d in &legacy.drafts {
        view.compare(
            &d.key,
            &format!("draft/{}", d.id),
            Some(d.base),
            Some(&d.actor),
            d.config.clone(),
            json!(c.components.get(&d.key).map(|x| &x.config)),
        )?;
    }
    Ok(view.comparison)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Decision {
    pub actor: String,
    pub at_ms: u64,
    pub target: Target,
    pub release: Reference,
    pub restored_from: Option<i64>,
    pub resolution: Option<Resolution>,
    pub build: Option<BuildReceipt>,
    pub review: Option<Integration>,
    pub failure: Option<String>,
}
const FAILURES: &str = "publication-failures-v1";
pub(in crate::releases::reviewed) struct Switch {
    pub decision: Decision,
    pub legacy: Option<LegacyCatalog>,
}

impl ProjectEnvironment<'_> {
    fn publisher(&self) -> Result<(&dyn Publisher, Target)> {
        self.allow(Action::Promote)?;
        let p = self.host.publisher().ok_or_else(unavailable)?;
        let target = p.target()?;
        if &target.workspace != self.workspace
            || target.application != self.env.app
            || !name(p.actor())
        {
            return Err(unavailable());
        }
        Ok((p, target))
    }
    fn baseline(&self) -> Result<LegacyCatalog> {
        let scope = self.workspace.scope(self.env.app)?;
        self.env
            .store
            .catalog()
            .map(|db| db.legacy_catalog(&scope))
            .unwrap_or_else(|| Ok(LegacyCatalog::default()))
    }
    pub fn compare_migration(&self, release: &Reference) -> Result<Comparison> {
        self.allow(Action::Read)?;
        let (p, target) = self.publisher()?;
        if self.load()?.1.authority.is_some()
            || release.build.repository != target.repository
            || release.build.root != target.root
            || release.build.application != target.application
        {
            return Err(unavailable());
        }
        let index = self.host.catalog(self.workspace, release)?;
        if index.candidate().reference()? != *release {
            return Err(git::drift());
        }
        compare(p, &target, &self.baseline()?, &index)
    }
    pub fn decisions(&self) -> Result<Vec<Decision>> {
        self.allow(Action::Audit)?;
        let mut decisions: Vec<_> = self.load()?.1.decisions.into_values().collect();
        let failures = self.env.load::<Vec<Decision>>(FAILURES)?.1;
        decisions.extend(failures);
        decisions.sort_by_key(|d| d.at_ms);
        Ok(decisions)
    }
    fn failed(&self, mut d: Decision, reason: &str) -> Result<()> {
        d.failure = Some(reason.into());
        for _ in 0..8 {
            let (rev, mut failures) = self.env.load::<Vec<Decision>>(FAILURES)?;
            failures.push(d.clone());
            if self
                .env
                .store
                .compare_exchange(FAILURES, &self.env.key, rev, json!(failures))
                .is_ok()
            {
                return Ok(());
            }
        }
        Err(Error("publication audit unavailable".into()))
    }
    /// A first publication requires a fresh comparison, even for an empty project.
    pub fn publish(
        &self,
        expected: Option<i64>,
        worker: &Prepared,
        resolution: Option<Resolution>,
    ) -> Result<Reviewed> {
        let (p, target) = self.publisher()?;
        let r = &worker.reference;
        if &worker.workspace != self.workspace
            || r.build.application != target.application
            || r.build.repository != target.repository
            || r.build.root != target.root
        {
            return Err(unavailable());
        }
        let mut d = Decision {
            actor: p.actor().into(),
            at_ms: unix_time_ms(),
            target: target.clone(),
            release: r.clone(),
            restored_from: None,
            resolution: None,
            build: None,
            review: None,
            failure: None,
        };
        let mut stage = "build";
        let result = (|| {
            worker.evidence.require_clean(&r.build)?;
            let receipt = p.receipt(r)?;
            stage = "integration";
            let review = p.integration(&r.build.commit)?;
            review.verify(&target, &r.build)?;
            stage = "artifact";
            receipt.verify(&target, &review, r, p.artifact(r)?)?;
            d.build = Some(receipt);
            d.review = Some(review);
            stage = "migration";
            let legacy = match self.load()?.1.authority {
                Some(old) if old == target && resolution.is_none() => None,
                None => {
                    let baseline = self.baseline()?;
                    let index = self.host.catalog(self.workspace, r)?;
                    if index.candidate().reference()? != *r {
                        return Err(git::drift());
                    }
                    let view = compare(p, &target, &baseline, &index)?;
                    let plan = resolution.ok_or_else(unavailable)?;
                    if view.hidden != 0
                        || plan.revision != view.revision
                        || plan.discard
                            != view.differences.into_iter().map(|item| item.id).collect()
                    {
                        return Err(Error(
                            "review or explicitly discard all current migration differences".into(),
                        ));
                    }
                    d.resolution = Some(plan);
                    Some(baseline)
                }
                _ => return Err(unavailable()),
            };
            stage = "readiness";
            p.ready(r, &worker.configuration)?.check(
                &self.host.catalog(self.workspace, r)?,
                r,
                &worker.configuration,
            )?;
            stage = "final review";
            let final_review = p.integration(&r.build.commit)?;
            final_review.verify(&target, &r.build)?;
            if p.target()? != target
                || p.actor() != d.actor
                || final_review.tree != d.build.as_ref().ok_or_else(unavailable)?.tree
            {
                return Err(unavailable());
            }
            d.review = Some(final_review);
            stage = "activation";
            self.switch(
                expected,
                r.clone(),
                worker.configuration.clone(),
                None,
                Some(Switch {
                    decision: d.clone(),
                    legacy,
                }),
            )
        })();
        if result.is_err() {
            self.failed(d, stage)?;
            return Err(Error(format!("publication blocked at {stage}")));
        }
        result
    }
    pub(in crate::releases::reviewed) fn restore_reviewed(
        &self,
        expected: i64,
        prior: &Reviewed,
    ) -> Result<Reviewed> {
        let (p, target) = self.publisher()?;
        let generation = prior.activation.generation;
        let ledger = self.load()?.1;
        let original = ledger.decisions.get(&generation).ok_or_else(unavailable)?;
        if original.target != target {
            return Err(unavailable());
        }
        let d = Decision {
            actor: p.actor().into(),
            at_ms: unix_time_ms(),
            restored_from: Some(generation),
            resolution: None,
            ..original.clone()
        };
        let r = &prior.activation.release;
        let op = (|| {
            if git::artifact_digest(p.artifact(r)?)? != r.build.artifact {
                return Err(git::drift());
            }
            p.ready(r, &prior.configuration)?.check(
                &self.host.catalog(self.workspace, r)?,
                r,
                &prior.configuration,
            )?;
            self.switch(
                Some(expected),
                r.clone(),
                prior.configuration.clone(),
                Some(generation),
                Some(Switch {
                    decision: d.clone(),
                    legacy: None,
                }),
            )
        })();
        if op.is_err() {
            self.failed(d, "rollback")?;
            return Err(Error("rollback blocked".into()));
        }
        op
    }
}

impl Switch {
    pub(in crate::releases::reviewed) fn commit(
        self,
        env: &ProjectEnvironment<'_>,
        rev: Option<u64>,
        ledger: &Ledger,
    ) -> Result<()> {
        if let Some(base) = self.legacy
            && let Some(db) = env.env.store.catalog()
        {
            return db.cutover(Cutover {
                scope: &env.workspace.scope(env.env.app)?,
                baseline: &base,
                ledger_key: &env.env.key,
                expected: rev,
                ledger: json!(ledger),
            });
        }
        env.env
            .store
            .compare_exchange(SCOPE, &env.env.key, rev, json!(ledger))
            .map(|_| ())
    }
}
