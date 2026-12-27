//! Immutable operator-supplied source snapshots. No ambient path fallback.
use super::*;
use nix::{
    dir::Dir,
    fcntl::{AtFlags, OFlag, open, openat},
    sys::stat::{Mode, SFlag, fstatat},
};
use std::{
    fs::File,
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};
fn flags() -> OFlag {
    OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC | OFlag::O_NONBLOCK
}
fn identity(file: &File) -> Result<String> {
    let md = file.metadata().map_err(|_| denied())?;
    hash(&(md.dev(), md.ino()))
}
fn directory(root: &Path) -> Result<(File, Vec<String>)> {
    if !root.is_absolute() || root == Path::new("/") {
        return Err(denied());
    }
    let f = flags() | OFlag::O_DIRECTORY;
    let mut fd = File::from(open("/", f, Mode::empty()).map_err(|_| denied())?);
    let mut ancestors = vec![];
    for seg in root.components().skip(1) {
        let Component::Normal(n) = seg else {
            return Err(denied());
        };
        ancestors.push(identity(&fd)?);
        fd = File::from(openat(&fd, n, f, Mode::empty()).map_err(|_| denied())?);
    }
    Ok((fd, ancestors))
}
struct Root {
    path: PathBuf,
    root: Arc<File>,
    partition: String,
    rev: String,
    parents: Vec<String>,
}
impl LocalFilesystem {
    pub fn rooted(
        scope: &Scope,
        id: &str,
        w: &WorkspaceSpec,
        mount: &str,
        path: &Path,
        rev: &str,
    ) -> Result<Arc<dyn WorkspaceFilesystem>> {
        w.validate()?;
        if !name(rev)
            || !w
                .mounts
                .iter()
                .any(|m| m.path == mount && m.filesystem.kind == Backend::Local)
        {
            return Err(denied());
        }
        let (root, parents) = directory(path)?;
        Ok(Arc::new(Root {
            path: path.to_owned(),
            root: Arc::new(root),
            partition: scope.partition(id, w, mount)?,
            rev: rev.into(),
            parents,
        }))
    }
}
impl WorkspaceFilesystem for Root {
    fn backend(&self) -> Backend {
        Backend::Local
    }
    fn persistent(&self) -> bool {
        true
    }
    fn namespace(&self) -> Result<String> {
        let (current, p) = directory(&self.path)?;
        let pin = identity(&self.root)?;
        if identity(&current)? != pin || p != self.parents {
            return Err(denied());
        }
        Ok(pin)
    }
    fn ancestors(&self) -> Result<Vec<String>> {
        Ok(self.parents.clone())
    }
    fn revision(&self) -> Result<String> {
        Ok(self.rev.clone())
    }
    fn open(&self, p: &str, f: &Filesystem) -> Result<Box<dyn Partition>> {
        if p != self.partition || f.mode != Access::ReadOnly {
            return Err(denied());
        }
        self.namespace()?;
        Ok(Box::new(Snapshot(self.root.clone())))
    }
}
pub(super) struct Snapshot(pub Arc<File>);
impl Snapshot {
    fn open(&self, path: &Relative, dir: bool) -> Result<File> {
        let mut fd = self.0.try_clone().map_err(|_| denied())?;
        let mut parts = path.0.split('/').filter(|x| !x.is_empty()).peekable();
        let dev = fd.metadata().map_err(|_| denied())?.dev();
        while let Some(n) = parts.next() {
            let folder = dir || parts.peek().is_some();
            let before = fstatat(&fd, n, AtFlags::AT_SYMLINK_NOFOLLOW).map_err(|_| denied())?;
            if SFlag::from_bits_truncate(before.st_mode) & SFlag::S_IFMT
                != if folder {
                    SFlag::S_IFDIR
                } else {
                    SFlag::S_IFREG
                }
                || !folder && before.st_nlink != 1
            {
                return Err(denied());
            }
            let flags = if folder {
                flags() | OFlag::O_DIRECTORY
            } else {
                flags()
            };
            let next = File::from(openat(&fd, n, flags, Mode::empty()).map_err(|_| denied())?);
            let md = next.metadata().map_err(|_| denied())?;
            if md.dev() != dev
                || md.ino() != before.st_ino
                || if folder {
                    !md.is_dir()
                } else {
                    !md.is_file() || md.nlink() != 1
                }
            {
                return Err(denied());
            }
            fd = next;
        }
        Ok(fd)
    }
}
impl Partition for Snapshot {
    fn list(&self, p: &Relative, limit: usize) -> Result<Vec<String>> {
        let fd = self.open(p, true)?;
        let mut dir = Dir::from_fd(
            openat(&fd, ".", flags() | OFlag::O_DIRECTORY, Mode::empty()).map_err(|_| denied())?,
        )
        .map_err(|_| denied())?;
        let mut out = vec![];
        for entry in dir.iter() {
            let item = entry.map_err(|_| denied())?;
            let n = item.file_name().to_str().map_err(|_| denied())?;
            if n == "." || n == ".." {
                continue;
            }
            if out.len() >= limit {
                return Err(denied());
            }
            let st = fstatat(&fd, n, AtFlags::AT_SYMLINK_NOFOLLOW).map_err(|_| denied())?;
            match SFlag::from_bits_truncate(st.st_mode) & SFlag::S_IFMT {
                SFlag::S_IFREG if st.st_nlink == 1 => (),
                SFlag::S_IFDIR => (),
                _ => return Err(denied()),
            }
            out.push(n.into())
        }
        if identity(&fd)? != identity(&self.open(p, true)?)? {
            return Err(denied());
        }
        Ok(out)
    }
    fn read(&self, p: &Relative, limit: usize) -> Result<Option<FileView>> {
        let f = self.open(p, false)?;
        let mut data = vec![];
        (&f).take(limit as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| denied())?;
        if data.len() > limit || identity(&f)? != identity(&self.open(p, false)?)? {
            return Err(denied());
        }
        FileView::from_bytes(data).map(Some)
    }
}
