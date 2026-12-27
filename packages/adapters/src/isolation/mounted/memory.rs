use super::*;
#[derive(Default)]
struct Contents {
    files: BTreeMap<String, Vec<u8>>,
    receipts: BTreeMap<String, String>,
}
/// Private in-memory namespace. Hosts may share a handle only for the exact same partition.
#[derive(Default, Clone)]
pub struct MemoryTree(Arc<Mutex<Contents>>);
impl WorkspaceFilesystem for MemoryFilesystem {
    fn backend(&self) -> Backend {
        Backend::Memory
    }
    fn namespace(&self) -> Result<String> {
        Ok("memory".into())
    }
    fn revision(&self) -> Result<String> {
        Ok("mem-v1".into())
    }
    fn open(&self, _: &str, _: &Filesystem) -> Result<Box<dyn Partition>> {
        Ok(Box::<MemoryTree>::default())
    }
}
impl Partition for MemoryTree {
    fn list(&self, p: &Relative, limit: usize) -> Result<Vec<String>> {
        let tree = self.0.lock().map_err(|_| denied())?;
        let prefix = if p.0.is_empty() {
            String::new()
        } else {
            format!("{}/", p.0)
        };
        let paths = tree
            .files
            .keys()
            .filter_map(|k| k.strip_prefix(&prefix)?.split('/').next())
            .collect::<BTreeSet<_>>();
        if paths.len() > limit {
            return Err(denied());
        }
        Ok(paths.into_iter().map(String::from).collect())
    }
    fn read(&self, p: &Relative, limit: usize) -> Result<Option<FileView>> {
        let tree = self.0.lock().map_err(|_| denied())?;
        tree.files
            .get(&p.0)
            .map(|v| {
                if v.len() > limit {
                    Err(denied())
                } else {
                    FileView::from_bytes(v.clone())
                }
            })
            .transpose()
    }
    fn receipt(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .0
            .lock()
            .map_err(|_| denied())?
            .receipts
            .get(key)
            .cloned())
    }
    fn commit(&self, w: &Mutation) -> Result<String> {
        let mut c = self.0.lock().map_err(|_| denied())?;
        if let Some(v) = c.receipts.get(&w.operation) {
            return if v == &w.digest {
                Ok(v.clone())
            } else {
                Err(denied())
            };
        }
        let path = &w.path.0;
        if c.files.get(path).map(hash).transpose()? != w.previous || c.receipts.len() >= 4096 {
            return Err(Error("stale_revision".into()));
        }
        if let Some(bytes) = &w.data {
            let mut total = bytes.len();
            for (key, file) in &c.files {
                if key != path {
                    let (a, b) = (path.to_ascii_lowercase(), key.to_ascii_lowercase());
                    if under(&a, &b) || under(&b, &a) {
                        return Err(denied());
                    }
                    total = total.saturating_add(file.len());
                }
            }
            if total > w.max_bytes || !c.files.contains_key(path) && c.files.len() >= w.max_files {
                return Err(Error("quota".into()));
            }
            c.files.insert(path.clone(), bytes.clone());
        } else if c.files.remove(path).is_none() {
            return Err(denied());
        }
        c.receipts.insert(w.operation.clone(), w.digest.clone());
        Ok(w.digest.clone())
    }
}
