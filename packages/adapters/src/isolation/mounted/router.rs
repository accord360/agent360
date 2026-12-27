use super::*;
use contract::{canonical, name, under};

pub struct Patch {
    pin: LeasePin,
    owner: String,
    path: String,
    mutation: Mutation,
    kind: Files,
}
pub struct Approved(Patch);
impl Patch {
    pub fn digest(&self) -> &str {
        &self.mutation.digest
    }
    pub fn target(&self) -> &str {
        &self.path
    }
    pub fn proposed(&self) -> Option<&[u8]> {
        self.mutation.data.as_deref()
    }
    pub fn base(&self) -> Option<&str> {
        self.mutation.previous.as_deref()
    }
    pub fn review(self, approve: impl FnOnce(&Patch) -> bool) -> Result<Approved> {
        if !approve(&self) {
            return Err(denied());
        }
        Ok(Approved(self))
    }
}
impl Lease {
    fn use_file(&self, scope: &Scope, op: Files) -> Result<()> {
        self.check(scope, op.permission())?;
        if !self.request.files.contains(&op) {
            return Err(denied());
        }
        let mut u = self.usage.lock().map_err(|_| denied())?;
        if u.0 >= self.spec.max_requests {
            return Err(Error("quota".into()));
        }
        u.0 += 1;
        Ok(())
    }
    fn charge(&self, n: usize) -> Result<()> {
        let mut u = self.usage.lock().map_err(|_| denied())?;
        if n > self.spec.max_bytes - u.1 {
            return Err(Error("quota".into()));
        }
        u.1 += n;
        Ok(())
    }
    pub(super) fn route(&self, path: &str) -> Result<(&Opened, Relative)> {
        canonical(path)?;
        let m = self
            .roots()
            .iter()
            .find(|m| under(path, &m.def.path))
            .ok_or_else(denied)?;
        Ok((
            m,
            Relative(path[m.def.path.len()..].trim_start_matches('/').into()),
        ))
    }
    pub fn list(&self, s: &Scope, path: &str) -> Result<Vec<String>> {
        self.use_file(s, Files::List)?;
        canonical(path)?;
        let mut names = BTreeSet::new();
        if let Ok((m, rel)) = self.route(path) {
            let mut aliases = BTreeSet::new();
            for n in m
                .tree
                .list(&rel, self.spec.max_files)
                .map_err(|_| denied())?
            {
                if n.contains('/')
                    || n.is_empty()
                    || !aliases.insert(n.to_ascii_lowercase())
                    || names.len() >= self.spec.max_files
                {
                    return Err(denied());
                }
                canonical(&format!("{}/{n}", path.trim_end_matches('/')))?;
                names.insert(n);
            }
        } else {
            let prefix = format!("{}/", path.trim_end_matches('/'));
            for m in self.roots() {
                if let Some(child) = m.def.path.strip_prefix(&prefix) {
                    names.insert(child.split('/').next().ok_or_else(denied)?.to_owned());
                }
            }
            if names.is_empty() || names.len() > self.spec.max_files {
                return Err(denied());
            }
        }
        self.charge(names.iter().map(String::len).sum())?;
        self.check(s, "list")?;
        Ok(names.into_iter().collect())
    }
    fn fetch(&self, s: &Scope, path: &str) -> Result<Option<FileView>> {
        self.use_file(s, Files::Read)?;
        let (m, rel) = self.route(path)?;
        if rel.0.is_empty() {
            return Err(denied());
        }
        let limit = m.def.filesystem.max_bytes.min(self.spec.max_bytes);
        let file = m.tree.read(&rel, limit).map_err(|_| denied())?;
        if let Some(f) = &file {
            if f.data.len() > limit || f.revision != hash(&f.data)? {
                return Err(denied());
            }
            self.charge(f.data.len())?;
        }
        self.check(s, "read")?;
        Ok(file)
    }
    pub fn read(&self, s: &Scope, path: &str) -> Result<FileView> {
        self.fetch(s, path)?.ok_or_else(denied)
    }
    pub fn propose(&self, s: &Scope, op: &str, path: &str, data: Option<Vec<u8>>) -> Result<Patch> {
        let kind = if data.is_some() {
            Files::ProposeWrite
        } else {
            Files::Delete
        };
        self.use_file(s, kind)?;
        let (m, rel) = self.route(path)?;
        if m.def.filesystem.mode != Access::Review
            || !name(op)
            || rel.0.is_empty()
            || data
                .as_ref()
                .is_some_and(|d| d.len() > m.def.filesystem.max_bytes)
        {
            return Err(denied());
        }
        let previous = self.fetch(s, path)?.map(|f| f.revision);
        if previous.is_none() && data.is_none() {
            return Err(denied());
        }
        let operation = hash(&(&self.pin.owner, op))?;
        let digest = hash(&(&self.pin, op, path, &previous, &data))?;
        let mutation = Mutation {
            operation,
            digest,
            path: rel,
            previous,
            data,
            max_bytes: m.def.filesystem.max_bytes,
            max_files: self.spec.max_files,
        };
        Ok(Patch {
            pin: self.pin.clone(),
            owner: self.pin.owner.clone(),
            path: path.into(),
            mutation,
            kind,
        })
    }
    pub fn apply(&self, s: &Scope, approved: &Approved) -> Result<String> {
        if s != &self.owner {
            return Err(denied());
        }
        let mut event =
            agent360_core::telemetry::Operation::start(agent360_core::telemetry::WORKSPACE);
        let p = &approved.0;
        event.workspace(
            &s.run,
            [&self.pin.instance, &p.mutation.operation, &s.consumer],
            "files",
            p.mutation.data.as_ref().map_or(0, Vec::len),
            false,
        );
        let result = self.commit_patch(s, p);
        if result.is_ok() {
            event.success()
        } else {
            event.reason(agent360_core::telemetry::Reason::StateConflict)
        }
        result
    }
    fn commit_patch(&self, s: &Scope, p: &Patch) -> Result<String> {
        let change = &p.mutation;
        let _serial = self.lock.lock().map_err(|_| denied())?;
        self.use_file(s, p.kind)?;
        let (m, _) = self.route(&p.path)?;
        if p.owner != self.pin.owner || p.pin != self.pin || m.def.filesystem.mode != Access::Review
        {
            return Err(denied());
        }
        if let Some(receipt) = m.tree.receipt(&change.operation).map_err(|_| denied())? {
            if receipt != change.digest {
                return Err(denied());
            }
            return Ok(receipt);
        }
        self.charge(change.data.as_ref().map_or(0, Vec::len))?;
        self.check(s, p.kind.permission())?;
        let receipt = m
            .tree
            .commit(change)
            .map_err(|_| Error("stale_revision_or_quota".into()))?;
        if receipt != change.digest {
            return Err(denied());
        }
        Ok(receipt)
    }
    pub fn rename(&self, _: &Scope, _: &str, _: &str) -> Result<()> {
        Err(Error("rename_unsupported".into()))
    }
}
/// A host can run these read checks with an explicitly populated fixture.
pub fn check_filesystem(lease: &Lease, scope: &Scope, path: &str, expected: &[u8]) -> Result<()> {
    if lease.read(scope, path)?.data != expected
        || lease.read(scope, "/../escape").is_ok()
        || lease
            .read(
                &Scope {
                    consumer: format!("{}/other", scope.consumer),
                    ..scope.clone()
                },
                path,
            )
            .is_ok()
    {
        return Err(denied());
    }
    Ok(())
}

impl Lease {
    pub fn requested(&self) -> &Requested {
        &self.request
    }
    pub fn file_tools(&self, s: &Scope) -> Result<Vec<Files>> {
        self.check(s, "open")?;
        Ok(self
            .request
            .files
            .iter()
            .copied()
            .filter(|f| {
                self.check(s, f.permission()).is_ok()
                    && (!matches!(f, Files::ProposeWrite | Files::Delete)
                        || self.request.files.contains(&Files::Read)
                            && self.check(s, "read").is_ok()
                            && self
                                .roots()
                                .iter()
                                .any(|m| m.def.filesystem.mode == Access::Review))
            })
            .collect())
    }
}
