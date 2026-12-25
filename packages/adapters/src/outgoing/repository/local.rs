//! Trusted local Git object resolver. No checkout, hooks, remote fetch or worktree reads.
use super::*;
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
pub struct Local {
    root: PathBuf,
    identity: String,
}
impl Local {
    pub fn open(root: &Path) -> Reply<Self> {
        check(root.is_absolute())?;
        let dir = root.canonicalize().map_err(|_| Failure::NotGit)?;
        check(dir == root)?;
        let git = root.join(".git");
        if !git.is_dir() || git.canonicalize().ok().as_ref() != Some(&git) {
            return Err(Failure::NotGit);
        }
        for f in ["HEAD", "config", "objects", "refs"] {
            let path = git.join(f);
            if path.canonicalize().ok().as_ref() != Some(&path) {
                return Err(Failure::NotGit);
            }
        }
        for f in [
            "commondir",
            "objects/info/alternates",
            "objects/info/http-alternates",
        ] {
            if git.join(f).symlink_metadata().is_ok() {
                return Err(Failure::Denied);
            }
        }
        let meta = git.metadata().map_err(|_| Failure::NotGit)?;
        #[cfg(unix)]
        let key = {
            use std::os::unix::fs::MetadataExt;
            (meta.dev(), meta.ino())
        };
        #[cfg(not(unix))]
        let key = meta.created().map_err(|_| Failure::Unsupported)?;
        let identity =
            agent360_core::catalog::git::digest(&(&git, key)).map_err(|_| Failure::Invalid)?;
        Ok(Self {
            root: dir,
            identity,
        })
    }
    pub fn identity(&self) -> &str {
        &self.identity
    }
    fn git(&self, c: &ExecutionControl, args: &[&str], max: usize) -> Reply<Vec<u8>> {
        let mut child = Command::new("git")
            .current_dir(&self.root)
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_ALLOW_PROTOCOL", "")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args([
                "--no-optional-locks",
                "--no-replace-objects",
                "--git-dir=.git",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Failure::Unavailable)?;
        let pipe = child.stdout.take().ok_or(Failure::Unavailable)?;
        let reader = std::thread::spawn(move || {
            let mut out = Vec::new();
            pipe.take(max as u64 + 1).read_to_end(&mut out).map(|_| out)
        });
        let start = Instant::now();
        let result = loop {
            if c.check().is_err() || start.elapsed() > Duration::from_secs(4) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::Cancelled);
            }
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) => std::thread::sleep(Duration::from_millis(4)),
                Err(_) => return Err(Failure::Unavailable),
            }
        };
        let bytes = reader
            .join()
            .map_err(|_| Failure::Unavailable)?
            .map_err(|_| Failure::Unavailable)?;
        if bytes.len() > max {
            return Err(Failure::Limit);
        }
        if !result.success() {
            return Err(Failure::MissingCommit);
        }
        Ok(bytes)
    }
}
impl Provider for Local {
    fn describe(&self) -> ProviderInfo {
        ProviderInfo {
            key: "local".into(),
            version: VERSION,
            label: "Local folder".into(),
            local: true,
        }
    }
    fn authorize(&self, g: &Grant, c: &ExecutionControl) -> Reply<()> {
        g.check(c)?;
        if Self::open(&self.root)?.identity != self.identity {
            return Err(Failure::Stale);
        }
        Ok(())
    }
    fn lookup(&self, g: &Grant, r: &Repository, c: &ExecutionControl) -> Reply<Repository> {
        self.authorize(g, c)?;
        g.permits(r)?;
        if r.id != self.identity {
            return Err(Failure::Stale);
        }
        Ok(r.clone())
    }
    fn refs(&self, g: &Grant, r: &Repository, c: &ExecutionControl) -> Reply<Vec<Revision>> {
        self.lookup(g, r, c)?;
        let commit = ObjectId(
            String::from_utf8(self.git(c, &["rev-parse", "--verify", "HEAD^{commit}"], 128)?)
                .map_err(|_| Failure::Invalid)?
                .trim()
                .into(),
        );
        commit.format()?;
        let head = String::from_utf8(self.git(c, &["rev-parse", "--abbrev-ref", "HEAD"], 540)?)
            .map_err(|_| Failure::Invalid)?;
        let name = head.trim().to_owned();
        Ok(vec![Revision {
            detached: name == "HEAD",
            name,
            commit,
        }])
    }
    fn tree(
        &self,
        g: &Grant,
        r: &Repository,
        pin: &ObjectId,
        c: &ExecutionControl,
    ) -> Reply<Vec<File>> {
        self.lookup(g, r, c)?;
        pin.format()?;
        let data = self.git(c, &["ls-tree", "-rz", &pin.0], 2_097_152)?;
        let mut files = Vec::new();
        for line in data.split(|b| *b == 0) {
            let Ok(s) = std::str::from_utf8(line) else {
                continue;
            };
            let Some((meta, path)) = s.split_once('\t') else {
                continue;
            };
            if let ["100644" | "100755", "blob", oid] =
                meta.split(' ').collect::<Vec<_>>().as_slice()
                && safe_path(path)
            {
                files.push(File {
                    path: path.into(),
                    object: (*oid).into(),
                })
            }
        }
        Ok(files)
    }
    fn read(
        &self,
        g: &Grant,
        r: &Repository,
        pin: &ObjectId,
        file: &File,
        c: &ExecutionControl,
    ) -> Reply<Vec<u8>> {
        self.lookup(g, r, c)?;
        pin.format()?;
        check(safe_path(&file.path))?;
        ObjectId(file.object.clone()).format()?;
        let entry = self.git(c, &["ls-tree", "-z", &pin.0, "--", &file.path], 1024)?;
        check(["100644", "100755"].iter().any(|mode| {
            entry == format!("{mode} blob {}\t{}\0", file.object, file.path).as_bytes()
        }))?;
        self.git(c, &["cat-file", "blob", &file.object], FILE_LIMIT)
    }
}
