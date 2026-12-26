//! Immutable, portable Git catalog records. Trust in a build comes from the
//! host's independently verified reference, never the candidate database.
pub mod checkout;
mod pin;
use super::{Descriptor, Manifest, Workspace};
use crate::{Error, Result};
pub use pin::{BuildState, Evidence, RunPin, artifact_digest, executable_digest};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub fn drift() -> Error {
    Error("verified Git snapshot unavailable or inconsistent".into())
}
fn hex(s: &str, size: usize) -> bool {
    s.len() == size
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && s.bytes().any(|b| b != b'0')
}
fn relative(s: &str) -> bool {
    s.len() <= 512
        && s.split('/').all(|part| {
            !matches!(part, "" | "." | "..")
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
}
pub fn digest(value: &impl Serialize) -> Result<String> {
    let mut canonical = serde_json::to_value(value).map_err(|_| drift())?;
    canonical.sort_all_objects();
    use std::fmt::Write;
    let mut output = String::with_capacity(64);
    for byte in Sha256::digest(serde_json::to_vec(&canonical).map_err(|_| drift())?) {
        write!(output, "{byte:02x}").map_err(|_| drift())?;
    }
    Ok(output)
}

/// Logical repository ID, never a clone URL. Artifact is the SHA-256 of the verified build.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Build {
    pub application: String,
    pub repository: String,
    pub root: String,
    pub commit: String,
    pub artifact: String,
}
impl Build {
    pub fn validate_project(
        application: &str,
        repository: &str,
        root: &str,
        commit: Option<&str>,
    ) -> Result<()> {
        if !relative(repository)
            || !relative(application)
            || !(root == "." || relative(root))
            || commit.is_some_and(|id| !hex(id, 40) && !hex(id, 64))
        {
            return Err(drift());
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<()> {
        Self::validate_project(
            &self.application,
            &self.repository,
            &self.root,
            Some(&self.commit),
        )?;
        if !hex(&self.artifact, 64) {
            return Err(drift());
        }
        Ok(())
    }
    pub fn namespace(&self, scope: &str) -> Result<String> {
        self.validate()?;
        let [tenant, project, environment, app]: [String; 4] =
            serde_json::from_str(scope).map_err(|_| drift())?;
        if self.application != app
            || (Workspace {
                tenant,
                project,
                environment,
            })
            .scope(&app)?
                != scope
        {
            return Err(drift());
        }
        Ok(format!(
            "git:v1:{}",
            digest(&(scope, &self.repository, &self.root))?
        ))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub build: Build,
    pub manifest: String,
    pub settings: String,
}
/// Supplied by a trusted deployment host. This record cannot select itself.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Activation {
    pub workspace: Workspace,
    pub release: Reference,
    pub generation: i64,
    pub predecessor: Option<i64>,
    pub audit_id: String,
}
impl Activation {
    pub fn validate(&self, workspace: &Workspace, application: &str) -> Result<()> {
        let r = &self.release;
        if workspace != &self.workspace
            || r.build.application != application
            || self.generation <= 0
            || self
                .predecessor
                .is_some_and(|n| n < 1 || n >= self.generation)
            || !relative(&self.audit_id)
            || !hex(&r.manifest, 64)
            || !hex(&r.settings, 64)
        {
            return Err(drift());
        }
        r.build.namespace(&workspace.scope(application)?)?;
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub path: String,
    pub digest: String,
    pub owners: BTreeSet<String>,
}
/// Source coordinates belong to the release, not the portable descriptor revision.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Membership {
    pub version: u32,
    pub source_index: String,
    pub sources: BTreeMap<String, Vec<Location>>,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub build: Build,
    pub membership: Membership,
    pub components: Manifest,
}
impl Candidate {
    pub fn reference(&self) -> Result<Reference> {
        self.build.validate()?;
        let index = &self.membership;
        if index.version != 1
            || !hex(&index.source_index, 64)
            || self.components.is_empty()
            || index.sources.keys().ne(self.components.keys())
            || !self
                .components
                .contains_key(&format!("application/{}", self.build.application))
        {
            return Err(drift());
        }
        for (key, d) in &self.components {
            let sources = &index.sources[key];
            if *key != d.key()
                || d.kind.is_empty()
                || d.id.is_empty()
                || !d.config.is_object()
                || d.schema["version"].as_u64().is_none_or(|v| v == 0)
                || d.references
                    .iter()
                    .any(|k| !self.components.contains_key(k))
                || (sources.is_empty() && !d.schema["read_only"].is_string())
                || sources.iter().any(|s| {
                    !relative(&s.path)
                        || !s.path.starts_with("src/agent360_src/")
                        || !hex(&s.digest, 64)
                        || !s.owners.contains(key)
                        || s.owners.iter().any(|k| !self.components.contains_key(k))
                })
            {
                return Err(drift());
            }
        }
        Ok(Reference {
            build: self.build.clone(),
            manifest: digest(self)?,
            settings: digest(&self.components)?,
        })
    }
    /// Verify against independently supplied evidence, including on every reload.
    pub fn verify(self, expected: &Reference) -> Result<Verified> {
        if self.reference()? != *expected {
            return Err(drift());
        }
        Ok(Verified(self))
    }
}
#[derive(Clone)]
pub struct Verified(Candidate);
impl Verified {
    pub fn candidate(&self) -> &Candidate {
        &self.0
    }
    pub fn revision(&self, key: &str) -> Result<String> {
        digest(self.0.components.get(key).ok_or_else(drift)?)
    }
    pub fn descriptor(&self, key: &str) -> Option<&Descriptor> {
        self.0.components.get(key)
    }
}

/// Evaluate these against *current* grants for each request, including historical reads.
/// CatalogStore is privileged infrastructure. Use search at caller-facing boundaries.
#[derive(Clone, Copy)]
pub enum Read<'a> {
    Release(&'a Workspace, &'a Reference),
    Component(&'a str),
    Field(&'a str, &'a str),
    Source(&'a str),
}
#[derive(Serialize)]
pub struct Search {
    pub totals: BTreeMap<String, usize>,
    pub entries: BTreeMap<String, serde_json::Value>,
}
pub fn search(
    store: &dyn super::CatalogStore,
    workspace: &Workspace,
    release: &Reference,
    query: &str,
    permits: impl Fn(Read<'_>) -> bool,
) -> Result<Search> {
    if !permits(Read::Release(workspace, release)) {
        return Err(drift());
    }
    let scope = workspace.scope(&release.build.application)?;
    let index = store.read_git(&scope, release)?;
    let data = index.candidate();
    let visible = |key: &str| permits(Read::Component(key));
    let mut results = Search {
        totals: BTreeMap::new(),
        entries: BTreeMap::new(),
    };
    for (key, d) in &data.components {
        if !visible(key) || !key.contains(query) {
            continue;
        }
        let group = d.schema["class"].as_str().ok_or_else(drift)?;
        let links: Vec<_> = d
            .references
            .iter()
            .filter(|target| visible(target))
            .collect();
        let mut config = serde_json::Map::new();
        let mut owners = BTreeMap::new();
        let complete = links.len() == d.references.len();
        for (k, v) in d.config.as_object().ok_or_else(drift)? {
            if !permits(Read::Field(key, k)) || !complete {
                continue;
            }
            let owner = &d.schema["fields"][k];
            if owner["owner"].as_str().is_some_and(visible) {
                config.insert(k.clone(), v.clone());
                owners.insert(k, owner);
            }
        }
        let mut entry =
            serde_json::json!({"class":group,"references":links,"config":config,"fields":owners});
        if permits(Read::Source(key)) {
            let files: Vec<_> = data.membership.sources[key]
                .iter()
                .filter(|file| {
                    file.owners
                        .iter()
                        .all(|k| visible(k) && permits(Read::Source(k)))
                })
                .collect();
            entry["files"] = serde_json::json!(files);
        }
        if complete
            && d.config
                .as_object()
                .is_some_and(|v| v.len() == config.len())
            && d.schema["placements"].as_object().is_none_or(|placements| {
                placements.values().all(|p| {
                    p["targets"]
                        .as_array()
                        .is_some_and(|vals| vals.iter().all(|v| v.as_str().is_some_and(visible)))
                })
            })
        {
            entry["contract"] = d.schema["contract"].clone();
            entry["placements"] = d.schema["placements"].clone();
            entry["revision"] = index.revision(key)?.into();
        }
        *results.totals.entry(group.to_owned()).or_default() += 1;
        results.entries.insert(key.clone(), entry);
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identities_are_complete_scoped_and_credential_free() -> Result<()> {
        let mut build = Build {
            application: "gtm".into(),
            repository: "org/repo".into(),
            root: "apps/gtm".into(),
            commit: "a".repeat(40),
            artifact: "b".repeat(64),
        };
        let ws = Workspace::default();
        let scope = ws.scope("gtm")?;
        let production = Workspace {
            environment: "production".into(),
            ..ws.clone()
        };
        assert_ne!(
            build.namespace(&scope)?,
            build.namespace(&production.scope("gtm")?)?
        );
        assert!(build.namespace(&ws.scope("other")?).is_err());
        for bad in ["abc", "HEAD", &"0".repeat(40), &"z".repeat(64)] {
            build.commit = bad.into();
            assert!(build.validate().is_err());
        }
        build.commit = "c".repeat(64);
        let selection = Activation {
            workspace: ws.clone(),
            release: Reference {
                build: build.clone(),
                manifest: "c".repeat(64),
                settings: "d".repeat(64),
            },
            generation: 2,
            predecessor: Some(1),
            audit_id: "promotion-1".into(),
        };
        selection.validate(&ws, "gtm")?;
        assert!(selection.validate(&production, "gtm").is_err());
        let mut wire = serde_json::to_value(selection).unwrap();
        wire["token"] = "private".into();
        assert!(serde_json::from_value::<Activation>(wire).is_err());
        build.root = "../elsewhere".into();
        assert!(build.validate().is_err());
        build.root = ".".into();
        build.repository = "https://user:password@host/repo".into();
        assert!(build.validate().is_err());
        let legacy: super::super::Snapshot =
            serde_json::from_str(r#"{"generation":1,"release":"old","components":{}}"#).unwrap();
        assert_eq!(legacy.release, "old");
        Ok(())
    }
}
