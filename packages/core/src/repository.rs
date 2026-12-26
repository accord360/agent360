//! Repository provider ABI v1. Only trusted hosts construct grants.
use crate::{ExecutionControl, unix_time_ms};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const VERSION: u16 = 1;
pub const FILE_LIMIT: usize = 262144;
pub const TREE_LIMIT: usize = 8192;
pub type Reply<T> = Result<T, Failure>;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    Denied,
    Missing,
    Stale,
    Unsupported,
    Throttled,
    Unavailable,
    Cancelled,
    Invalid,
    NotGit,
    MissingCommit,
    Limit,
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Failure {}
pub fn check(ok: bool) -> Reply<()> {
    ok.then_some(()).ok_or(Failure::Invalid)
}
pub fn name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        && !s.contains("..")
}
pub fn safe_path(s: &str) -> bool {
    s.len() <= 512 && s.split('/').all(name)
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ObjectId(pub String);
impl ObjectId {
    pub fn format(&self) -> Reply<&'static str> {
        check(
            self.0
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                && self.0.bytes().any(|b| b != b'0'),
        )?;
        match self.0.len() {
            40 => Ok("sha1"),
            64 => Ok("sha256"),
            _ => Err(Failure::Invalid),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Repository {
    pub id: String,
    pub locator: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Revision {
    pub name: String,
    pub commit: ObjectId,
    pub detached: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub object: String,
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ProviderInfo {
    pub key: String,
    pub version: u16,
    pub label: String,
    pub local: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub tenant: String,
    pub principal: String,
    pub instance: String,
    pub installation: String,
    pub expires_ms: u64,
    pub repositories: Vec<Repository>,
    #[serde(default)]
    pub local_apply: bool,
    #[serde(default)]
    pub review: bool,
}
impl Grant {
    pub fn check(&self, control: &ExecutionControl) -> Reply<()> {
        control.check().map_err(|_| Failure::Cancelled)?;
        if unix_time_ms() >= self.expires_ms {
            return Err(Failure::Denied);
        }
        Ok(())
    }
    pub fn permits(&self, r: &Repository) -> Reply<()> {
        if self.repositories.contains(r) {
            Ok(())
        } else {
            Err(Failure::Denied)
        }
    }
}
#[derive(Default, Clone, Copy, Serialize, Debug)]
pub struct ReviewSupport {
    pub expected_head: bool,
    pub reconciliation: bool,
    pub verified_events: bool,
}
mod review;
pub use review::*;
/// Optional, server-only extension. Each operation must reauthorize the scoped grant.
pub trait ReviewExtension: Send + Sync {
    fn support(&self) -> ReviewSupport;
    /// Atomically fast-forward the scoped branch, or reconcile an identical write.
    fn write(&self, _: &ReviewContext<'_>, _: &ReviewPatch) -> Reply<ObjectId> {
        Err(Failure::Unsupported)
    }
    /// Find by exact repository, source branch and base, including closed reviews.
    fn find(&self, _: &ReviewContext<'_>) -> Reply<Option<RemoteReview>> {
        Err(Failure::Unsupported)
    }
    /// Create only if absent. A retry must return the same review.
    fn open(&self, _: &ReviewContext<'_>, _: &ObjectId) -> Reply<RemoteReview> {
        Err(Failure::Unsupported)
    }
}
/// One trusted implementation per configured provider instance and installation.
/// Never return raw provider errors or fetch a moving head for a pinned read.
pub trait Provider: Send + Sync + std::any::Any {
    fn describe(&self) -> ProviderInfo;
    fn authorize(&self, grant: &Grant, c: &ExecutionControl) -> Reply<()>;
    fn lookup(&self, grant: &Grant, r: &Repository, c: &ExecutionControl) -> Reply<Repository>;
    fn refs(&self, grant: &Grant, r: &Repository, c: &ExecutionControl) -> Reply<Vec<Revision>>;
    fn tree(
        &self,
        grant: &Grant,
        r: &Repository,
        pin: &ObjectId,
        c: &ExecutionControl,
    ) -> Reply<Vec<File>>;
    fn read(
        &self,
        grant: &Grant,
        r: &Repository,
        pin: &ObjectId,
        file: &File,
        c: &ExecutionControl,
    ) -> Reply<Vec<u8>>;
    fn reviews(&self) -> Option<&dyn ReviewExtension> {
        None
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Installation {
    pub provider: ProviderInfo,
    pub instance: String,
    pub installation: String,
    pub local_apply: bool,
    pub review: Option<ReviewSupport>,
}
#[derive(Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}
pub struct Access {
    provider: Box<dyn Provider>,
    grant: Grant,
    info: ProviderInfo,
}
#[derive(Default)]
pub struct Registry(BTreeMap<String, Access>);
impl Registry {
    pub fn register(&mut self, g: Grant, p: impl Provider + 'static) -> Reply<()> {
        let info = p.describe();
        if info.version != VERSION {
            return Err(Failure::Unsupported);
        }
        check(
            [
                &g.tenant,
                &g.principal,
                &g.instance,
                &g.installation,
                &info.key,
            ]
            .iter()
            .all(|s| name(s))
                && !info.label.is_empty()
                && info.label.len() <= 80
                && info
                    .label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" ._-".contains(&b)),
        )?;
        check((1..=128).contains(&g.repositories.len()))?;
        let mut ids = BTreeSet::new();
        let mut labels = BTreeSet::new();
        for r in &g.repositories {
            check(
                name(&r.id)
                    && safe_path(&r.locator)
                    && ids.insert(&r.id)
                    && labels.insert(&r.locator),
            )?;
        }
        check(
            !self.0.contains_key(&g.instance)
                && !self.0.values().any(|v| {
                    v.info.key == info.key
                        && (v.info != info || v.provider.as_ref().type_id() != p.type_id())
                }),
        )?;
        self.0.insert(
            g.instance.clone(),
            Access {
                provider: Box::new(p),
                grant: g,
                info,
            },
        );
        Ok(())
    }
    pub fn access(
        &self,
        tenant: &str,
        actor: &str,
        instance: &str,
        c: &ExecutionControl,
    ) -> Reply<&Access> {
        let a = self
            .0
            .get(instance)
            .filter(|a| a.grant.tenant == tenant && a.grant.principal == actor)
            .ok_or(Failure::Denied)?;
        a.check(c)?;
        Ok(a)
    }
    pub fn list(&self, tenant: &str, actor: &str, c: &ExecutionControl) -> Vec<Installation> {
        self.0
            .keys()
            .filter_map(|k| self.access(tenant, actor, k, c).ok().map(Access::info))
            .collect()
    }
}
impl Access {
    pub fn grant(&self) -> &Grant {
        &self.grant
    }
    pub fn info(&self) -> Installation {
        Installation {
            provider: self.info.clone(),
            instance: self.grant.instance.clone(),
            installation: self.grant.installation.clone(),
            local_apply: self.info.local && self.grant.local_apply,
            review: self
                .provider
                .reviews()
                .filter(|_| self.grant.review && !self.info.local)
                .map(|x| x.support()),
        }
    }
    pub fn check(&self, c: &ExecutionControl) -> Reply<()> {
        self.grant.check(c)?;
        self.provider.authorize(&self.grant, c)?;
        self.grant.check(c)
    }
    pub fn lookup(&self, locator: &str, c: &ExecutionControl) -> Reply<Repository> {
        self.check(c)?;
        let expected = self
            .grant
            .repositories
            .iter()
            .find(|r| r.locator == locator)
            .ok_or(Failure::Denied)?;
        let r = self.provider.lookup(&self.grant, expected, c)?;
        self.check(c)?;
        if &r != expected {
            return Err(Failure::Stale);
        }
        Ok(r)
    }
    pub fn repositories(&self, c: &ExecutionControl) -> Reply<Vec<Repository>> {
        self.check(c)?;
        let mut out = vec![];
        for r in &self.grant.repositories {
            match self.lookup(&r.locator, c) {
                Ok(r) => out.push(r),
                Err(Failure::Missing | Failure::Denied) => continue,
                Err(e) => return Err(e),
            }
        }
        self.check(c)?;
        Ok(out)
    }
    pub fn refs(&self, r: &Repository, c: &ExecutionControl) -> Reply<Vec<Revision>> {
        self.grant.permits(r)?;
        self.lookup(&r.locator, c)?;
        let refs = self.provider.refs(&self.grant, r, c)?;
        let mut seen = BTreeSet::new();
        check(refs.len() <= 2048)?;
        for v in &refs {
            v.commit.format()?;
            check(safe_path(&v.name) && seen.insert(&v.name))?;
        }
        self.check(c)?;
        Ok(refs)
    }
    pub fn resolve(&self, r: &Repository, branch: &str, c: &ExecutionControl) -> Reply<Revision> {
        self.refs(r, c)?
            .into_iter()
            .find(|v| v.name == branch)
            .ok_or(Failure::Missing)
    }
    pub fn tree<'a>(
        &'a self,
        r: &Repository,
        pin: &ObjectId,
        c: &ExecutionControl,
    ) -> Reply<Tree<'a>> {
        self.grant.permits(r)?;
        self.lookup(&r.locator, c)?;
        pin.format()?;
        let files = self.provider.tree(&self.grant, r, pin, c)?;
        if files.len() > TREE_LIMIT {
            return Err(Failure::Limit);
        }
        let mut entries = BTreeMap::new();
        for file in files {
            if !safe_path(&file.path) {
                continue;
            }
            check(name(&file.object) && entries.insert(file.path.clone(), file).is_none())?;
        }
        self.check(c)?;
        Ok(Tree {
            access: self,
            repository: r.clone(),
            pin: pin.clone(),
            entries,
        })
    }
    /// Cursors describe only an offset into this exact authorized page set.
    pub fn page<T: Serialize>(
        &self,
        scope: &str,
        rows: Vec<T>,
        limit: usize,
        cursor: Option<&str>,
    ) -> Reply<Page<T>> {
        check((1..=100).contains(&limit))?;
        let fingerprint =
            crate::catalog::git::digest(&(&self.grant, &self.info, scope, &rows, limit))
                .map_err(|_| Failure::Invalid)?;
        let start = match cursor {
            None => 0,
            Some(v) => v
                .strip_prefix(&fingerprint)
                .and_then(|x| x.parse::<usize>().ok())
                .filter(|n| *n > 0 && *n < rows.len() && n % limit == 0)
                .ok_or(Failure::Stale)?,
        };
        let end = start + limit;
        Ok(Page {
            next: (end < rows.len()).then(|| format!("{fingerprint}{end}")),
            items: rows.into_iter().skip(start).take(limit).collect(),
        })
    }
}
pub struct Tree<'a> {
    access: &'a Access,
    repository: Repository,
    pin: ObjectId,
    entries: BTreeMap<String, File>,
}
impl Tree<'_> {
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
    pub fn get(&self, path: &str) -> Option<&File> {
        self.entries.get(path)
    }
    pub fn read(&self, path: &str, c: &ExecutionControl) -> Reply<Vec<u8>> {
        self.access.check(c)?;
        check(safe_path(path))?;
        let file = self.get(path).ok_or(Failure::Missing)?;
        let data =
            self.access
                .provider
                .read(&self.access.grant, &self.repository, &self.pin, file, c)?;
        self.access.check(c)?;
        if data.len() > FILE_LIMIT {
            return Err(Failure::Limit);
        }
        Ok(data)
    }
}
