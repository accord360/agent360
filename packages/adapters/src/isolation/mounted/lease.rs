use super::*;
#[derive(Clone, Serialize, PartialEq, Eq)]
pub struct Scope {
    pub tenant: String,
    pub project: String,
    pub deployment: String,
    pub subject: String,
    pub system: bool,
    pub consumer: String,
    pub run: String,
    pub thread: Option<String>,
}
impl Scope {
    pub fn authority(
        &self,
        workspace: &str,
        spec: &WorkspaceSpec,
        request: &Requested,
    ) -> Result<String> {
        if !name(workspace)
            || [
                &self.tenant,
                &self.project,
                &self.deployment,
                &self.subject,
                &self.consumer,
                &self.run,
            ]
            .iter()
            .any(|s| s.trim().is_empty() || s.len() > 512)
            || spec.lifetime == Lifetime::Thread
                && self
                    .thread
                    .as_ref()
                    .is_none_or(|t| t.trim().is_empty() || t.len() > 512)
        {
            return Err(denied());
        }
        hash(&(self, workspace, spec, request))
    }
    pub fn partition(&self, workspace: &str, spec: &WorkspaceSpec, mount: &str) -> Result<String> {
        let mut identity = self.clone();
        if spec.lifetime == Lifetime::Thread {
            identity.run.clear();
        }
        hash(&(identity, workspace, spec, mount))
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct LeasePin {
    pub instance: String,
    pub revision: String,
    pub owner: String,
    pub expires: u64,
    pub bindings: BTreeMap<String, String>,
}
#[derive(Clone)]
pub struct Relative(pub(super) String);
impl Relative {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
pub struct FileView {
    pub data: Vec<u8>,
    pub revision: String,
}
impl FileView {
    pub fn from_bytes(data: Vec<u8>) -> Result<Self> {
        Ok(Self {
            revision: hash(&data)?,
            data,
        })
    }
}
/// Implementations must confine every operation to the opaque partition passed to open.
pub trait WorkspaceFilesystem: Send + Sync {
    fn backend(&self) -> Backend;
    fn revision(&self) -> Result<String>;
    fn namespace(&self) -> Result<String>;
    fn ancestors(&self) -> Result<Vec<String>> {
        Ok(vec![])
    }
    fn persistent(&self) -> bool {
        false
    }
    fn open(&self, partition: &str, limits: &Filesystem) -> Result<Box<dyn Partition>>;
}
pub trait Partition: Send + Sync {
    fn list(&self, folder: &Relative, limit: usize) -> Result<Vec<String>>;
    fn read(&self, path: &Relative, limit: usize) -> Result<Option<FileView>>;
    /// Commit only if the preceding revision matches. Store receipt atomically with bytes.
    fn commit(&self, _write: &Mutation) -> Result<String> {
        Err(denied())
    }
    fn receipt(&self, _operation: &str) -> Result<Option<String>> {
        Ok(None)
    }
    fn close(&mut self) -> Result<()> {
        Ok(())
    }
}
pub struct Mutation {
    pub operation: String,
    pub digest: String,
    pub path: Relative,
    pub previous: Option<String>,
    pub data: Option<Vec<u8>>,
    pub max_files: usize,
    pub max_bytes: usize,
}
pub type Bindings = BTreeMap<String, Arc<dyn WorkspaceFilesystem>>;
pub(super) struct Opened {
    pub def: Mount,
    pub adapter: Arc<dyn WorkspaceFilesystem>,
    pub tree: Box<dyn Partition>,
    pub partition: String,
}
#[derive(Default)]
struct Resources(Vec<Opened>);
impl Resources {
    fn close(&mut self) -> Result<()> {
        let mut failed = false;
        while let Some(mut o) = self.0.pop() {
            failed |= o.tree.close().is_err();
        }
        if failed {
            Err(Error("cleanup_required".into()))
        } else {
            Ok(())
        }
    }
}
impl Drop for Resources {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
pub struct Lease {
    pub(super) owner: Scope,
    pub(super) request: Requested,
    pub(super) spec: WorkspaceSpec,
    pub(super) grant: Grant,
    pub(super) pin: LeasePin,
    resources: Resources,
    pub(super) usage: Mutex<(usize, usize)>,
    pub(super) lock: Mutex<()>,
    closed: bool,
}
impl Lease {
    pub fn open(
        scope: &Scope,
        id: &str,
        spec: &WorkspaceSpec,
        request: Requested,
        grant: Grant,
        bindings: &Bindings,
        resume: Option<&LeasePin>,
    ) -> Result<Self> {
        spec.validate()?;
        request.validate(spec)?;
        let owner = scope.authority(id, spec, &request)?;
        grant.check(&owner, "open")?;
        let now = unix_time_ms();
        let deadline = now.saturating_add(spec.ttl_ms).min(grant.expires);
        let mut pin = LeasePin {
            instance: match resume {
                Some(pin) => pin.instance.clone(),
                None => nonce()?,
            },
            revision: spec.revision()?,
            owner,
            expires: resume.map_or(deadline, |r| r.expires),
            bindings: BTreeMap::new(),
        };
        if pin.expires > deadline
            || pin.expires <= now
            || resume.is_some() && spec.lifetime != Lifetime::Thread
        {
            return Err(denied());
        }
        let mut resources = Resources::default();
        let mut roots = BTreeSet::new();
        let mut parents = BTreeSet::new();
        for m in &spec.mounts {
            if !request.mounts.is_empty() && !request.mounts.contains(&m.path) {
                continue;
            }
            let fs = &m.filesystem;
            grant.check(&pin.owner, &format!("mount:{}", m.path))?;
            let partition = scope.partition(id, spec, &m.path)?;
            let adapter: Arc<dyn WorkspaceFilesystem> = if fs.kind == Backend::Memory {
                Arc::new(MemoryFilesystem)
            } else {
                bindings.get(&fs.binding).ok_or_else(denied)?.clone()
            };
            let revision = adapter.revision()?;
            let namespace = if fs.kind == Backend::Memory {
                partition.clone()
            } else {
                adapter.namespace()?
            };
            let ancestors = adapter.ancestors()?;
            if parents.contains(&namespace) || ancestors.iter().any(|n| roots.contains(n)) {
                return Err(denied());
            }
            parents.extend(ancestors);
            if namespace.is_empty()
                || revision.is_empty()
                || !roots.insert(namespace.clone())
                || fs.kind != adapter.backend()
                || spec.lifetime == Lifetime::Thread && !adapter.persistent()
            {
                return Err(denied());
            }
            let identity = hash(&(&namespace, &revision, &partition))?;
            if resume.is_some_and(|p| {
                p.owner != pin.owner
                    || p.revision != pin.revision
                    || p.bindings.get(&m.path) != Some(&identity)
            }) {
                return Err(Error("stale_revision".into()));
            }
            pin.bindings.insert(m.path.clone(), identity);
            let tree = adapter.open(&partition, fs).map_err(|_| denied())?;
            resources.0.push(Opened {
                def: m.clone(),
                adapter,
                tree,
                partition,
            });
        }
        if resume.is_some_and(|p| p != &pin) {
            return Err(denied());
        }
        grant.check(&pin.owner, "open")?;
        let out = Self {
            owner: scope.clone(),
            request,
            spec: spec.clone(),
            pin,
            resources,
            grant,
            usage: Mutex::default(),
            lock: Mutex::default(),
            closed: false,
        };
        out.check(scope, "open")?;
        Ok(out)
    }
    pub fn pin(&self) -> &LeasePin {
        &self.pin
    }
    pub fn close(&mut self) -> Result<()> {
        self.closed = true;
        self.resources.close()
    }
    pub fn check(&self, scope: &Scope, op: &str) -> Result<()> {
        if self.closed || scope != &self.owner || self.pin.expires <= unix_time_ms() {
            return Err(denied());
        }
        self.grant.check(&self.pin.owner, op)?;
        for m in &self.resources.0 {
            let ns = if m.def.filesystem.kind == Backend::Memory {
                m.partition.clone()
            } else {
                m.adapter.namespace()?
            };
            if self.pin.bindings[&m.def.path] != hash(&(ns, m.adapter.revision()?, &m.partition))? {
                return Err(Error("stale_revision".into()));
            }
        }
        Ok(())
    }
    pub(super) fn roots(&self) -> &[Opened] {
        &self.resources.0
    }
}
