//! Inputs supplied by authenticated host adapters, never by the Studio request.
//! Require review of the whole resulting tree, even after a merge or rebase.
use super::*;
use agent360_core::repository::{ObjectId, name, safe_path};
use std::{collections::BTreeSet, io::Read};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Target {
    pub workspace: Workspace,
    pub application: String,
    pub installation: String,
    pub repository: String,
    pub root: String,
    pub branch: String,
    pub checks: BTreeSet<String>,
    pub builder: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Integration {
    pub target: Target,
    pub integrated: ObjectId,
    pub tree: ObjectId,
    pub protected: bool,
    pub authors: BTreeSet<String>,
    pub reviewer: String,
    pub approved_head: ObjectId,
    pub approved_tree: ObjectId,
    pub approval_current: bool,
    /// Required named checks mapped to the commit on which each passed.
    pub passed: BTreeMap<String, ObjectId>,
}

impl Integration {
    pub fn verify(&self, target: &Target, build: &git::Build) -> Result<()> {
        build.validate()?;
        target.workspace.scope(&target.application)?;
        let format = self.integrated.format().map_err(|_| git::drift())?;
        if &self.target != target
            || !name(&target.installation)
            || !safe_path(&target.branch)
            || target.branch.starts_with("agent360/")
            || target.branch.ends_with(".lock")
            || !name(&target.builder)
            || !self.protected
            || target.application != build.application
            || target.repository != build.repository
            || target.root != build.root
            || self.integrated.0 != build.commit
            || self.tree.format() != Ok(format)
            || self.approved_head.format() != Ok(format)
            || !self.approval_current
            || self.approved_tree != self.tree
            || !name(&self.reviewer)
            || self.authors.is_empty()
            || self.authors.iter().any(|a| !name(a) || a == &self.reviewer)
            || target.checks.is_empty()
            || target
                .checks
                .iter()
                .any(|check| !safe_path(check) || self.passed.get(check) != Some(&self.integrated))
        {
            return Err(Error(
                "protected integration, independent review or required checks missing".into(),
            ));
        }
        Ok(())
    }
}

/// Immutable external record authenticated by the operator's build service.
/// Its settings digest is portable. The readiness receipt separately pins the
/// resolved non-secret configuration for each destination.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BuildReceipt {
    pub builder: String,
    pub job: String,
    pub toolchain: String,
    pub release: Reference,
    pub tree: ObjectId,
    pub checkout: Evidence,
    pub locked: bool,
    pub isolated: bool,
    pub tested: bool,
    pub catalog_checked: bool,
}
impl BuildReceipt {
    pub fn verify(
        &self,
        target: &Target,
        integration: &Integration,
        release: &Reference,
        artifact: impl Read,
    ) -> Result<()> {
        integration.verify(target, &release.build)?;
        self.checkout.require_clean(&release.build)?;
        if &self.release != release
            || self.builder != target.builder
            || !name(&self.job)
            || self.toolchain.trim().is_empty()
            || self.toolchain.len() > 256
            || self.tree != integration.tree
            || !self.locked
            || !self.isolated
            || !self.tested
            || !self.catalog_checked
            || git::artifact_digest(artifact)? != release.build.artifact
        {
            return Err(Error("trusted build evidence mismatch".into()));
        }
        Ok(())
    }
}

mod migration;
mod studio;
pub(super) use migration::Switch;
pub use migration::{Comparison, Decision, Difference, Publisher, Readiness, Resolution};
pub use studio::{Confirmation, Destination, StudioController};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integrated_tree_and_exact_artifact() -> Result<()> {
        let target = Target {
            workspace: Workspace::default(),
            application: "app".into(),
            installation: "host".into(),
            repository: "org/app".into(),
            root: ".".into(),
            branch: "main".into(),
            checks: BTreeSet::from(["ci".into()]),
            builder: "builder".into(),
        };
        let bytes = b"fixture binary";
        for (head, commit) in [("a", "a"), ("a", "b"), ("b", "c"), ("c", "d")] {
            let sha = ObjectId(commit.repeat(40));
            let tree = ObjectId("e".repeat(40));
            let review = Integration {
                target: target.clone(),
                integrated: sha.clone(),
                tree: tree.clone(),
                protected: true,
                authors: BTreeSet::from(["editor".into()]),
                reviewer: "other".into(),
                approved_head: ObjectId(head.repeat(40)),
                approved_tree: tree.clone(),
                approval_current: true,
                passed: BTreeMap::from([("ci".into(), sha.clone())]),
            };
            let build = git::Build {
                application: "app".into(),
                repository: target.repository.clone(),
                root: ".".into(),
                commit: sha.0.clone(),
                artifact: git::artifact_digest(&bytes[..])?,
            };
            let release = Reference {
                build,
                manifest: "a".repeat(64),
                settings: "f".repeat(64),
            };
            let receipt = BuildReceipt {
                builder: target.builder.clone(),
                job: "job".into(),
                toolchain: "rustc".into(),
                release: release.clone(),
                tree,
                checkout: Evidence::parse(&format!("{}:000", sha.0)),
                locked: true,
                isolated: true,
                tested: true,
                catalog_checked: true,
            };
            let valid = |r: &Integration, b: &BuildReceipt, s: &Reference, data: &[u8]| {
                b.verify(&target, r, s, data).is_ok()
            };
            assert!(valid(&review, &receipt, &release, bytes));
            assert!(!valid(&review, &receipt, &release, b"other artifact"));
            for i in 0..14 {
                let (mut r, mut b, mut s) = (review.clone(), receipt.clone(), release.clone());
                match i {
                    0 => r.approval_current = false,
                    1 => r.reviewer = "editor".into(),
                    2 => r.tree = ObjectId("f".repeat(40)),
                    3 => r.passed.clear(),
                    4 => r.protected = false,
                    5 => r.target.workspace.tenant = "foreign".into(),
                    6 => b.locked = false,
                    7 => b.tested = false,
                    8 => b.isolated = false,
                    9 => b.checkout.state = git::BuildState::Unknown,
                    10 => s.settings = "b".repeat(64),
                    11 => s.build.commit = "f".repeat(40),
                    12 => b.builder = "other".into(),
                    _ => {
                        r.passed.insert("ci".into(), ObjectId("f".repeat(40)));
                    }
                }
                assert!(!valid(&r, &b, &s, bytes));
            }
        }
        Ok(())
    }
}
