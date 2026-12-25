//! Customer-side example. Replace the immutable fixture with a trusted Git service.
use agent360_sdk::sources::*;
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
pub struct PrivateGit {
    pub files: BTreeMap<String, Vec<u8>>,
    pub commit: String,
    pub revoked: Arc<AtomicBool>,
    pub version: u16,
    pub extension: bool,
}
impl ReviewExtension for PrivateGit {
    fn support(&self) -> ReviewSupport {
        ReviewSupport {
            expected_head: true,
            ..Default::default()
        }
    }
}
impl Provider for PrivateGit {
    fn describe(&self) -> ProviderInfo {
        ProviderInfo {
            key: "private".into(),
            version: self.version,
            label: "Private Git".into(),
            local: false,
        }
    }
    fn authorize(&self, g: &Grant, c: &ExecutionControl) -> Reply<()> {
        g.check(c)?;
        if self.revoked.load(Ordering::Acquire) || g.installation != "engineering" {
            return Err(Failure::Denied);
        }
        Ok(())
    }
    fn lookup(&self, g: &Grant, r: &Repository, c: &ExecutionControl) -> Reply<Repository> {
        self.authorize(g, c)?;
        g.permits(r)?;
        if r.id != "42" || r.locator != "org/mono" {
            return Err(Failure::Missing);
        }
        Ok(r.clone())
    }
    fn refs(&self, g: &Grant, r: &Repository, c: &ExecutionControl) -> Reply<Vec<Revision>> {
        self.lookup(g, r, c)?;
        Ok(["main", "preview"]
            .into_iter()
            .map(|n| Revision {
                name: n.into(),
                commit: ObjectId(self.commit.clone()),
                detached: false,
            })
            .collect())
    }
    fn tree(
        &self,
        g: &Grant,
        r: &Repository,
        pin: &ObjectId,
        c: &ExecutionControl,
    ) -> Reply<Vec<File>> {
        self.lookup(g, r, c)?;
        if pin.0 != self.commit {
            return Err(Failure::Missing);
        }
        Ok(self
            .files
            .keys()
            .enumerate()
            .map(|(i, path)| File {
                path: path.clone(),
                object: format!("blob-{i}"),
            })
            .collect())
    }
    fn read(
        &self,
        g: &Grant,
        r: &Repository,
        pin: &ObjectId,
        file: &File,
        c: &ExecutionControl,
    ) -> Reply<Vec<u8>> {
        if !self.tree(g, r, pin, c)?.contains(file) {
            return Err(Failure::Missing);
        }
        Ok(self.files[&file.path].clone())
    }
    fn reviews(&self) -> Option<&dyn ReviewExtension> {
        self.extension.then_some(self)
    }
}
