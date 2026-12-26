//! Source discovery projects only metadata from pinned objects. No runtime store or compiler.
use super::*;
use crate::{
    ProjectSources,
    workspace::{ProjectBinding, digest, project_roots},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
const ENTRY: &str = "src/agent360_src/project.rs";
const INDEX: &str = "studio.bindings.json";
const WORKSPACE: &str = "agent360.workspace.toml";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub tenant: String,
    pub provider: String,
    pub instance: String,
    pub installation: String,
    pub repository: String,
    pub project: ProjectBinding,
}
/// Issued by an independent build verifier, never taken from a repository.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub identity: Identity,
    pub commit: ObjectId,
    pub entry_digest: String,
    pub index_digest: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Runtime {
    pub identity: Identity,
    pub commit: ObjectId,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allow {
    pub repository: String,
    pub project: ProjectBinding,
    /// Empty grants the source subtree. Otherwise require an exact file match.
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub evidence: Option<Evidence>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub instance: String,
    pub locator: String,
    pub branch: String,
    pub commit: ObjectId,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Binding {
    pub identity: Identity,
    pub principal: String,
    pub locator: String,
    pub revision: Revision,
    pub format: String,
    pub entry_path: String,
    pub entry_object: Option<String>,
    pub entry_digest: Option<String>,
    pub index_digest: Option<String>,
    pub mapping: String,
}
#[derive(Debug, Serialize, Clone)]
pub struct Component {
    pub key: String,
    pub class: String,
    pub files: Vec<String>,
}
#[derive(Debug, Serialize, Clone)]
pub struct SourceView {
    pub binding: Binding,
    pub files: Vec<String>,
    pub components: Vec<Component>,
    pub verified: bool,
    pub runtime_mismatch: bool,
    pub deployed: Option<ObjectId>,
    pub local_apply: bool,
    pub remote_review: bool,
}
pub(super) fn path(p: &ProjectBinding, file: &str) -> String {
    if p.root == "." {
        file.into()
    } else {
        format!("{}/{file}", p.root)
    }
}
fn permitted(a: &Allow, file: &str) -> bool {
    safe_path(file)
        && file.starts_with("src/agent360_src/")
        && matches!(file.rsplit('.').next(), Some("rs" | "md" | "json" | "toml"))
        && (a.paths.is_empty() || a.paths.iter().any(|p| p == file))
}
fn text(tree: &Tree<'_>, path: &str, c: &ExecutionControl) -> Reply<String> {
    String::from_utf8(tree.read(path, c)?).map_err(|_| Failure::Invalid)
}
pub(crate) fn hash(value: &impl Serialize) -> Reply<String> {
    crate::git::digest(value).map_err(|_| Failure::Invalid)
}
pub(crate) struct Resolution<'a> {
    pub access: &'a Access,
    pub repository: Repository,
    pub revision: Revision,
    pub tree: Tree<'a>,
    pub roots: Vec<&'a Allow>,
    pub mapping: String,
}
impl<'a> Resolution<'a> {
    pub fn load(
        access: &'a Access,
        policy: &'a [Allow],
        target: &Target,
        refresh: bool,
        c: &ExecutionControl,
    ) -> Reply<Self> {
        let r = access.lookup(&target.locator, c)?;
        let rev = access.resolve(&r, &target.branch, c)?;
        if !refresh && rev.commit != target.commit {
            return Err(Failure::Stale);
        }
        let tree = access.tree(&r, &rev.commit, c)?;
        let grants: Vec<_> = policy.iter().filter(|a| a.repository == r.id).collect();
        let raw = tree
            .get(WORKSPACE)
            .map(|_| text(&tree, WORKSPACE, c))
            .transpose()?;
        let allowed = if let Some(raw) = &raw {
            project_roots(raw).map_err(|_| Failure::Invalid)?
        } else {
            if grants.len() != 1 {
                return Err(Failure::Denied);
            }
            vec![grants[0].project.clone()]
        };
        let mut roots = Vec::new();
        let mut ids = BTreeSet::new();
        for a in grants {
            let p = &a.project;
            if !allowed.contains(p) {
                continue;
            }
            check(
                name(&p.id)
                    && name(&p.application)
                    && (p.root == "." || safe_path(&p.root))
                    && ids.insert(p.id.clone()),
            )?;
            if !permitted(a, ENTRY) {
                continue;
            }
            if tree.get(&path(p, ENTRY)).is_some() || tree.get(&path(p, INDEX)).is_some() {
                roots.push(a)
            }
        }
        roots.sort_by_key(|a| &a.project.id);
        if roots.is_empty() {
            return Err(Failure::Missing);
        }
        let mapping = hash(&(raw, &roots, access.info()))?;
        Ok(Self {
            access,
            repository: r,
            revision: rev,
            tree,
            roots,
            mapping,
        })
    }
    pub fn confirm(&self, c: &ExecutionControl) -> Reply<()> {
        if self
            .access
            .resolve(&self.repository, &self.revision.name, c)?
            != self.revision
        {
            return Err(Failure::Stale);
        }
        Ok(())
    }
    pub fn inspect(
        &self,
        project: &str,
        runtime: Option<&Runtime>,
        c: &ExecutionControl,
    ) -> Reply<SourceView> {
        let a = *self
            .roots
            .iter()
            .find(|p| p.project.id == project)
            .ok_or(Failure::Denied)?;
        let p = &a.project;
        let info = self.access.info();
        let g = self.access.grant();
        let identity = Identity {
            tenant: g.tenant.clone(),
            provider: info.provider.key,
            instance: g.instance.clone(),
            installation: g.installation.clone(),
            repository: self.repository.id.clone(),
            project: p.clone(),
        };
        let entry = path(p, ENTRY);
        let index = path(p, INDEX);
        let entry_object = self.tree.get(&entry).map(|f| f.object.clone());
        let entry_digest = self
            .tree
            .get(&entry)
            .map(|_| text(&self.tree, &entry, c).map(|s| digest(&s)))
            .transpose()?;
        let raw = self
            .tree
            .get(&index)
            .map(|_| text(&self.tree, &index, c))
            .transpose()?;
        let index_digest = raw.as_deref().map(digest);
        let prefix = path(p, "");
        let files: BTreeSet<_> = self
            .tree
            .paths()
            .filter_map(|s| s.strip_prefix(&prefix))
            .filter(|s| permitted(a, s))
            .map(str::to_owned)
            .collect();
        if files.len() > 2048 {
            return Err(Failure::Limit);
        }
        let map = raw
            .as_ref()
            .and_then(|s| serde_json::from_str::<ProjectSources>(s).ok())
            .filter(|m| {
                m.version == 2
                    && m.project == p.application
                    && m.components
                        .get(&format!("application/{}", p.application))
                        .is_some_and(|v| v == &[ENTRY])
                    && m.components
                        .keys()
                        .filter(|s| s.starts_with("application/"))
                        .count()
                        == 1
                    && m.components.values().all(|paths| {
                        !paths.is_empty()
                            && paths
                                .iter()
                                .all(|s| safe_path(s) && self.tree.get(&path(p, s)).is_some())
                    })
            });
        let verified = map.is_some()
            && a.evidence.as_ref().is_some_and(|v| {
                v.identity == identity
                    && v.commit == self.revision.commit
                    && Some(&v.entry_digest) == entry_digest.as_ref()
                    && Some(&v.index_digest) == index_digest.as_ref()
            });
        let mut components = vec![];
        // An index is only an assertion until verified. Restrict untrusted labels to simple IDs.
        if let Some(map) = map {
            for (key, paths) in map.components {
                let Some((kind, id)) = key.split_once('/') else {
                    continue;
                };
                if !name(kind)
                    || (!verified && !name(id))
                    || key.len() > 256
                    || key.chars().any(char::is_control)
                    || !paths.iter().all(|p| files.contains(p))
                {
                    continue;
                }
                let class = if map.system.contains_key(&key) {
                    "system"
                } else {
                    match kind {
                        "step" => "placement",
                        "binding" | "agent-tool" | "route" | "surface-option" => "relationship",
                        _ => "definition",
                    }
                };
                components.push(Component {
                    key,
                    class: class.into(),
                    files: paths,
                });
            }
        }
        let runtime_mismatch =
            runtime.is_some_and(|r| r.identity != identity || r.commit.format().is_err());
        let deployed = runtime
            .filter(|_| !runtime_mismatch)
            .map(|r| r.commit.clone());
        let binding = Binding {
            identity,
            principal: g.principal.clone(),
            locator: self.repository.locator.clone(),
            revision: self.revision.clone(),
            format: self.revision.commit.format()?.into(),
            entry_path: entry,
            entry_object,
            entry_digest,
            index_digest,
            mapping: self.mapping.clone(),
        };
        self.confirm(c)?;
        Ok(SourceView {
            binding,
            files: files.into_iter().collect(),
            components,
            verified,
            runtime_mismatch,
            deployed,
            local_apply: verified
                && !runtime_mismatch
                && !self.revision.detached
                && info.local_apply,
            remote_review: verified
                && !runtime_mismatch
                && info.review.is_some_and(|s| s.expected_head),
        })
    }
}
