use super::{Grant, denied, hash};
use agent360_core::Result;
use std::collections::BTreeMap;

/// Virtual, regular files only. Never resolve a path on the host.
pub enum Artifact {
    File(String),
    Symlink(String),
}
pub type Files = BTreeMap<String, String>;
pub struct Workspace {
    scope: String,
    instance: String,
    writable: bool,
    files: Files,
    receipts: Vec<Receipt>,
}
fn valid(path: &str) -> bool {
    path.len() <= 512
        && path.split('/').all(|part| {
            !matches!(part, "" | "." | "..")
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        })
}
fn validate(files: &Files) -> Result<()> {
    if files.len() > 256
        || files.values().map(String::len).sum::<usize>() > 4 * 1024 * 1024
        || files.keys().any(|path| {
            !valid(path)
                || path
                    .match_indices('/')
                    .any(|(i, _)| files.contains_key(&path[..i]))
        })
    {
        return Err(denied());
    }
    Ok(())
}
pub struct PatchSet {
    instance: String,
    pub revision: usize,
    pub changes: Files,
}
impl PatchSet {
    pub fn digest(&self) -> Result<String> {
        hash(&(&self.instance, self.revision, &self.changes))
    }
    pub fn review(&self, approve: impl FnOnce(&Self) -> bool) -> Result<Approval> {
        if !approve(self) {
            return Err(denied());
        }
        Ok(Approval(self.digest()?))
    }
}
pub struct Approval(String);
pub struct Receipt {
    pub digest: String,
    pub revision: usize,
}

impl Workspace {
    pub fn mount(scope: &str, writable: bool, entries: BTreeMap<String, Artifact>) -> Result<Self> {
        if scope.trim().is_empty() {
            return Err(denied());
        }
        let mut files = Files::new();
        for (name, entry) in entries {
            let Artifact::File(contents) = entry else {
                return Err(denied());
            };
            files.insert(name, contents);
        }
        validate(&files)?;
        Ok(Self {
            scope: scope.into(),
            instance: agent360_core::telemetry::TraceContext::fresh().trace_id,
            writable,
            files,
            receipts: vec![],
        })
    }
    /// Borrowed handles cannot outlive the mount or overlap a commit.
    pub fn list(&self, grant: &Grant) -> Result<Vec<&str>> {
        grant.check(&self.scope, "read")?;
        Ok(self.files.keys().map(String::as_str).collect())
    }
    pub fn open<'a>(&'a self, grant: &Grant, path: &str) -> Result<&'a str> {
        grant.check(&self.scope, "read")?;
        self.files.get(path).map(String::as_str).ok_or_else(denied)
    }
    pub fn propose(&self, grant: &Grant, changes: Files) -> Result<PatchSet> {
        grant.check(&self.scope, "read")?;
        if changes.is_empty() {
            return Err(denied());
        }
        validate(&changes)?;
        Ok(PatchSet {
            instance: self.instance.clone(),
            revision: self.receipts.len(),
            changes,
        })
    }
    pub fn apply(
        &mut self,
        grant: &Grant,
        patch: PatchSet,
        approval: Approval,
    ) -> Result<&Receipt> {
        grant.check(&self.scope, "write")?;
        if !self.writable
            || patch.instance != self.instance
            || patch.revision != self.receipts.len()
            || patch.digest()? != approval.0
        {
            return Err(denied());
        }
        let mut staged = self.files.clone();
        staged.extend(patch.changes);
        validate(&staged)?;
        let revision = self.receipts.len() + 1;
        grant.check(&self.scope, "write")?;
        self.receipts.push(Receipt {
            digest: approval.0,
            revision,
        });
        self.files = staged;
        Ok(&self.receipts[revision - 1])
    }
    pub fn history(&self, grant: &Grant) -> Result<&[Receipt]> {
        grant.check(&self.scope, "read")?;
        Ok(&self.receipts)
    }
}
