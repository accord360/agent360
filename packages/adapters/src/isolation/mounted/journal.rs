use super::*;
use nix::{
    fcntl::{OFlag, openat},
    sys::stat::Mode,
};
use std::{
    fs::{DirBuilder, File},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::Path,
};
/// Private, trusted operator directory. No PID-based recovery.
pub struct PrivateReceipts(File);
fn uncertain() -> Error {
    Error("outcome_unknown".into())
}
impl PrivateReceipts {
    pub fn open(dir: &Path) -> Result<Self> {
        if !dir.is_absolute() {
            return Err(denied());
        }
        match DirBuilder::new().mode(0o700).create(dir) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            _ => return Err(denied()),
        }
        if dir.canonicalize().map_err(|_| denied())? != dir {
            return Err(denied());
        }
        let f = File::open(dir).map_err(|_| denied())?;
        let md = f.metadata().map_err(|_| denied())?;
        if !md.is_dir() || md.mode() & 0o077 != 0 {
            return Err(denied());
        }
        Ok(Self(f))
    }
    fn load(&self, key: &str, ext: &str) -> Result<Option<Vec<u8>>> {
        if !name(key) {
            return Err(denied());
        }
        let n = format!("{key}.{ext}");
        let fd = match openat(
            &self.0,
            n.as_str(),
            OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK | OFlag::O_CLOEXEC,
            Mode::empty(),
        ) {
            Ok(fd) => fd,
            Err(nix::errno::Errno::ENOENT) => return Ok(None),
            _ => return Err(uncertain()),
        };
        let f = File::from(fd);
        let md = f.metadata().map_err(|_| uncertain())?;
        if !md.is_file() || md.nlink() != 1 || md.mode() & 0o077 != 0 || md.len() > 20 << 20 {
            return Err(uncertain());
        }
        let mut bytes = vec![];
        f.take(20 << 20)
            .read_to_end(&mut bytes)
            .map_err(|_| uncertain())?;
        Ok(Some(bytes))
    }
    fn store(&self, k: &str, e: &str, b: &[u8]) -> Result<()> {
        if !name(k) {
            return Err(denied());
        }
        let n = format!("{k}.{e}");
        let mut f = File::from(
            openat(
                &self.0,
                n.as_str(),
                OFlag::O_WRONLY
                    | OFlag::O_CREAT
                    | OFlag::O_EXCL
                    | OFlag::O_NOFOLLOW
                    | OFlag::O_CLOEXEC,
                Mode::from_bits_truncate(0o600),
            )
            .map_err(|_| uncertain())?,
        );
        f.write_all(b)
            .and_then(|_| f.sync_all())
            .and_then(|_| self.0.sync_all())
            .map_err(|_| uncertain())
    }
}
impl JobReceipts for PrivateReceipts {
    fn reconcile(&self, k: &str, d: &str) -> Result<Option<JobResult>> {
        let Some(pin) = self.load(k, "intent")? else {
            return if self.load(k, "result")?.is_none() {
                Ok(None)
            } else {
                Err(uncertain())
            };
        };
        if pin != d.as_bytes() {
            return Err(uncertain());
        }
        let b = self.load(k, "result")?.ok_or_else(uncertain)?;
        let (signature, result): (String, JobResult) =
            serde_json::from_slice(&b).map_err(|_| uncertain())?;
        if hash(&(k, d, &result))? != signature {
            return Err(uncertain());
        }
        Ok(Some(result))
    }
    fn reserve(&self, k: &str, d: &str) -> Result<()> {
        self.store(k, "intent", d.as_bytes())
    }
    fn finish(&self, k: &str, d: &str, r: &JobResult) -> Result<()> {
        if self.load(k, "intent")?.as_deref() != Some(d.as_bytes()) {
            return Err(uncertain());
        }
        let bytes = serde_json::to_vec(&(hash(&(k, d, r))?, r)).map_err(|_| uncertain())?;
        self.store(k, "result", &bytes)
    }
}
