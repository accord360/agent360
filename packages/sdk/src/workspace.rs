//! Trusted host grants intersect a repository manifest. Discovery never loads project code.
pub mod deployment;
pub use crate::project::{Workspace, WorkspaceMount};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, env, fs, path::Path};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProjectBinding {
    pub id: String,
    pub root: String,
    pub application: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    projects: Vec<ProjectBinding>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Selection {
    #[serde(flatten)]
    pub binding: ProjectBinding,
    pub revision: String,
    pub index_digest: String,
    pub entry_digest: String,
}

pub struct Inventory {
    pub projects: Vec<Selection>,
    multiple: bool,
}
fn denied() -> Error {
    Error("workspace selection unavailable or ambiguous".into())
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
fn read(path: &Path) -> Result<String> {
    let meta = path.symlink_metadata().map_err(|_| denied())?;
    if !meta.is_file() || meta.len() > 262144 || path.canonicalize().map_err(|_| denied())? != path
    {
        return Err(denied());
    }
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::nlink(&meta) != 1 {
        return Err(denied());
    }
    fs::read_to_string(path).map_err(|_| denied())
}
pub(crate) fn digest(s: &str) -> String {
    use std::fmt::Write;
    let mut hex = String::with_capacity(64);
    for b in Sha256::digest(s.as_bytes()) {
        write!(hex, "{b:02x}").unwrap();
    }
    hex
}
impl Inventory {
    pub fn load(root: &Path, grants: &[ProjectBinding]) -> Result<Self> {
        let root = root.canonicalize().map_err(|_| denied())?;
        let raw = read(&root.join("agent360.workspace.toml"))?;
        let manifest = parse_manifest(&raw)?;
        let mut projects = vec![];
        let mut seen = BTreeSet::new();
        for grant in grants {
            if !seen.insert(&grant.id) || !manifest.projects.contains(grant) {
                return Err(denied());
            }
            let folder = root.join(&grant.root);
            let source = read(&folder.join("src/agent360_src/project.rs"))?;
            let index = read(&folder.join("studio.bindings.json"))?;
            let mapped: crate::ProjectSources =
                serde_json::from_str(&index).map_err(|_| denied())?;
            if source.trim().is_empty()
                || mapped.version != 2
                || mapped.project != grant.application
                || mapped
                    .components
                    .get(&format!("application/{}", grant.application))
                    .is_none_or(|paths| paths != &["src/agent360_src/project.rs"])
                || mapped
                    .components
                    .keys()
                    .filter(|k| k.starts_with("application/"))
                    .count()
                    != 1
            {
                return Err(denied());
            }
            projects.push(Selection {
                binding: grant.clone(),
                revision: digest(&raw),
                index_digest: digest(&index),
                entry_digest: digest(&source),
            });
        }
        projects.sort_by(|a, b| a.binding.id.cmp(&b.binding.id));
        Ok(Self {
            projects,
            multiple: manifest.projects.len() > 1,
        })
    }
    pub fn select(&self, id: Option<&str>) -> Result<&Selection> {
        match id {
            Some(id) => self.projects.iter().find(|p| p.binding.id == id),
            None if !self.multiple => self.projects.first(),
            _ => None,
        }
        .ok_or_else(denied)
    }
    /// No implicit grants from the checkout itself.
    pub fn configured() -> Result<Option<Self>> {
        match (
            env::var_os("AGENT360_WORKSPACE_ROOT"),
            env::var_os("AGENT360_PROJECT_BINDINGS"),
        ) {
            (None, None) => {
                if env::current_dir()
                    .map_err(|_| denied())?
                    .ancestors()
                    .any(|dir| {
                        dir.join("agent360.workspace.toml")
                            .symlink_metadata()
                            .is_ok()
                    })
                {
                    return Err(denied());
                }
                Ok(None)
            }
            (Some(root), Some(bindings)) if Path::new(&root).is_absolute() => {
                let grants: Vec<ProjectBinding> =
                    serde_json::from_str(bindings.to_str().ok_or_else(denied)?)
                        .map_err(|_| denied())?;
                Self::load(Path::new(&root), &grants).map(Some)
            }
            _ => Err(denied()),
        }
    }
}
impl Selection {
    pub fn verify(
        &self,
        app: &str,
        hashes: &std::collections::BTreeMap<String, String>,
    ) -> Result<()> {
        if self.binding.application != app
            || hashes.get("studio.bindings.json") != Some(&self.index_digest)
            || hashes.get("src/agent360_src/project.rs") != Some(&self.entry_digest)
        {
            return Err(denied());
        }
        Ok(())
    }
}

pub fn projects_command(args: &[String]) -> Result<()> {
    let inventory = Inventory::configured()?.ok_or_else(denied)?;
    let data = match args {
        [list] if list == "list" => serde_json::to_string(&inventory.projects),
        [show, option, id] if show == "show" && option == "--project" => {
            serde_json::to_string(inventory.select(Some(id))?)
        }
        _ => {
            return Err(Error(
                "usage: projects list | projects show --project ID".into(),
            ));
        }
    };
    println!("{}", data.map_err(|_| denied())?);
    Ok(())
}

fn parse_manifest(raw: &str) -> Result<Manifest> {
    let manifest: Manifest = toml::from_str(raw).map_err(|_| denied())?;
    if manifest.version != 1 || !(1..=128).contains(&manifest.projects.len()) {
        return Err(denied());
    }
    let mut ids = BTreeSet::new();
    let mut roots = Vec::<String>::new();
    for p in &manifest.projects {
        let path = p.root.to_ascii_lowercase();
        if p.id == "default"
            || !identifier(&p.id)
            || !identifier(&p.application)
            || !ids.insert(&p.id)
            || !path.split('/').all(identifier)
            || roots.iter().any(|other| {
                Path::new(other).starts_with(&path) || Path::new(&path).starts_with(other)
            })
        {
            return Err(denied());
        }
        roots.push(path);
    }
    Ok(manifest)
}
pub(crate) fn project_roots(raw: &str) -> Result<Vec<ProjectBinding>> {
    Ok(parse_manifest(raw)?.projects)
}
