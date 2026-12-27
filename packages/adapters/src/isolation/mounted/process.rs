use super::*;
use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{DirBuilder, File},
    io::{Read, Write},
    os::unix::{
        fs::{DirBuilderExt, MetadataExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{RecvTimeoutError, sync_channel},
};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Trust {
    #[default]
    Disabled,
    Shared,
    SingleOperator,
}
#[derive(Clone, Serialize)]
pub enum Argument {
    Literal(String),
    Choice { key: String, values: Vec<String> },
    Count { key: String, max: u32 },
}
/// Approve only trusted, non-detaching programs in an operator-controlled directory.
#[derive(Serialize)]
pub struct CommandTemplate {
    binary: PathBuf,
    identity: String,
    args: Vec<Argument>,
}
fn executable(path: &Path) -> Result<String> {
    if !path.is_absolute() || path.canonicalize().map_err(|_| denied())? != path {
        return Err(denied());
    }
    let mut f = File::open(path).map_err(|_| denied())?;
    let md = f.metadata().map_err(|_| denied())?;
    if !md.is_file() || md.mode() & 0o111 == 0 || md.mode() & 0o6022 != 0 || md.len() > 256 << 20 {
        return Err(denied());
    }
    let mut h = Sha256::new();
    let mut buf = [0; 16384];
    loop {
        let n = f.read(&mut buf).map_err(|_| denied())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    hash(&(md.dev(), md.ino(), md.len(), h.finalize().as_slice()))
}
impl CommandTemplate {
    pub fn pin(path: &Path, args: Vec<Argument>) -> Result<Self> {
        let identity = executable(path)?;
        Ok(Self {
            binary: path.into(),
            identity,
            args,
        })
    }
    fn resolve(&self, c: &Call) -> Result<Vec<String>> {
        if executable(&self.binary)? != self.identity {
            return Err(Error("stale_revision".into()));
        }
        let mut inputs = c.arguments.clone();
        let mut out = vec![];
        for arg in &self.args {
            out.push(match arg {
                Argument::Literal(value) => value.clone(),
                Argument::Choice { key, values } => inputs
                    .remove(key)
                    .filter(|v| name(v) && !v.starts_with('-') && values.contains(v))
                    .ok_or_else(denied)?,
                Argument::Count { key, max } => inputs
                    .remove(key)
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|n| n <= max)
                    .ok_or_else(denied)?
                    .to_string(),
            })
        }
        if !inputs.is_empty() {
            return Err(denied());
        }
        Ok(out)
    }
}
pub struct LocalSandbox {
    templates: BTreeMap<String, CommandTemplate>,
    scratch: PathBuf,
    root: String,
}
impl LocalSandbox {
    pub fn trusted() -> SandboxSpec {
        SandboxSpec::new(Provider::Local, "local")
    }
    pub fn enable(
        trust: Trust,
        root: &Path,
        templates: BTreeMap<String, CommandTemplate>,
    ) -> Result<Self> {
        if trust != Trust::SingleOperator
            || templates.is_empty()
            || templates.keys().any(|x| !name(x))
        {
            return Err(denied());
        }
        let root_id = private_dir(root)?;
        Ok(Self {
            templates,
            scratch: root.into(),
            root: root_id,
        })
    }
    fn template(&self, c: &Call) -> Result<&CommandTemplate> {
        self.templates.get(&c.command).ok_or_else(denied)
    }
}
fn private_dir(root: &Path) -> Result<String> {
    if root.canonicalize().map_err(|_| denied())? != root {
        return Err(denied());
    }
    let md = root.metadata().map_err(|_| denied())?;
    if !md.is_dir() || md.mode() & 0o077 != 0 {
        return Err(denied());
    }
    hash(&(md.dev(), md.ino()))
}
struct Scratch {
    dir: PathBuf,
    pin: String,
    clean: bool,
}
impl Scratch {
    fn create(root: &Path) -> Result<Self> {
        let dir = root.join(format!("agent360-{}", nonce()?));
        DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|_| denied())?;
        Ok(Self {
            pin: private_dir(&dir)?,
            dir,
            clean: false,
        })
    }
    fn clean(&mut self) -> Result<()> {
        if private_dir(&self.dir).ok().as_ref() != Some(&self.pin)
            || std::fs::remove_dir_all(&self.dir).is_err()
        {
            return Err(Error("cleanup_required".into()));
        }
        self.clean = true;
        Ok(())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if !self.clean {
            let _ = self.clean();
        }
    }
}
struct Group {
    child: Child,
    pid: Pid,
    closed: bool,
}
impl Group {
    fn stop(&mut self) -> Result<()> {
        if self.closed {
            return Ok(());
        }
        let signal = |s| match killpg(self.pid, s) {
            Ok(()) | Err(nix::errno::Errno::ESRCH) => Ok(()),
            Err(_) => Err(Error("cleanup_required".into())),
        };
        if self.child.try_wait().map_err(|_| denied())?.is_none() {
            signal(Signal::SIGTERM)?;
            std::thread::sleep(Duration::from_millis(25));
        }
        let done = self.child.try_wait().map_err(|_| denied())?.is_some();
        if !done || !matches!(killpg(self.pid, None), Err(nix::errno::Errno::ESRCH)) {
            signal(Signal::SIGKILL)?;
        }
        self.child
            .wait()
            .map_err(|_| Error("cleanup_required".into()))?;
        self.closed = true;
        Ok(())
    }
}
impl Drop for Group {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
fn pump(group: &mut Group, j: &Dispatch<'_>, control: &mut dyn ProcessControl) -> Result<i32> {
    let child = &mut group.child;
    let mut stdin = child.stdin.take().ok_or_else(denied)?;
    let data = j.call.stdin.clone();
    let writer = std::thread::spawn(move || stdin.write_all(&data));
    let pipes: [Box<dyn Read + Send>; 2] = [
        Box::new(child.stdout.take().ok_or_else(denied)?),
        Box::new(child.stderr.take().ok_or_else(denied)?),
    ];
    let (tx, rx) = sync_channel(4);
    for (n, mut pipe) in pipes.into_iter().enumerate() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut data = [0; 4096];
            loop {
                match pipe.read(&mut data) {
                    Ok(0) => break,
                    Ok(count) => {
                        if tx.send(Ok((n == 1, data[..count].to_vec()))).is_err() {
                            break;
                        }
                    }
                    Err(_) => {
                        let _ = tx.send(Err(denied()));
                        break;
                    }
                }
            }
        });
    }
    drop(tx);
    loop {
        control.check()?;
        match rx.recv_timeout(Duration::from_millis(5)) {
            Ok(r) => {
                let (err, bytes) = r?;
                control.chunk(err, &bytes)?
            }
            Err(RecvTimeoutError::Timeout) => (),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    loop {
        control.check()?;
        if let Some(status) = child.try_wait().map_err(|_| denied())? {
            if writer.is_finished() {
                writer.join().map_err(|_| denied())?.map_err(|_| denied())?;
            }
            return Ok(status.code().unwrap_or(-1));
        }
        std::thread::sleep(Duration::from_millis(5))
    }
}
impl SandboxBackend for LocalSandbox {
    fn capabilities(&self) -> Result<Capabilities> {
        if private_dir(&self.scratch)? != self.root {
            return Err(denied());
        }
        Ok(Capabilities {
            provider: Provider::Local,
            revision: hash(&(&self.templates, &self.root))?,
            commands: self.templates.keys().cloned().collect(),
            staged: true,
            shared: false,
            desktop: false,
            duplex: false,
            isolated: false,
            max_ms: 60000,
            max_bytes: 4 << 20,
        })
    }
    fn accepts(&self, c: &Call) -> Result<()> {
        self.template(c)?.resolve(c).map(drop)
    }
    fn execute(&self, j: Dispatch<'_>, ctrl: &mut dyn ProcessControl) -> Result<(i32, Manifest)> {
        self.capabilities()?.validate(j.spec)?;
        ctrl.check()?;
        let mut scratch = Scratch::create(&self.scratch)?;
        let run = (|| {
            for (name, data) in j.input {
                contract::canonical(&format!("/{name}"))?;
                let out = scratch.dir.join(name);
                std::fs::create_dir_all(out.parent().ok_or_else(denied)?).map_err(|_| denied())?;
                File::create_new(out)
                    .and_then(|mut f| f.write_all(data))
                    .map_err(|_| denied())?;
            }
            let t = self.template(j.call)?;
            let args = t.resolve(j.call)?;
            ctrl.check()?;
            let child = Command::new(&t.binary)
                .args(args)
                .env_clear()
                .env("LANG", "C")
                .env("HOME", &scratch.dir)
                .env("TMPDIR", &scratch.dir)
                .current_dir(&scratch.dir)
                .process_group(0)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|_| denied())?;
            let mut group = Group {
                pid: Pid::from_raw(child.id() as i32),
                child,
                closed: false,
            };
            let code = pump(&mut group, &j, ctrl);
            group.stop()?;
            let exit = code?;
            ctrl.check()?;
            let mut results = Manifest::new();
            if exit == 0
                && let View::Staged { outputs, .. } = &j.spec.view
            {
                let snapshot =
                    local::Snapshot(Arc::new(File::open(&scratch.dir).map_err(|_| denied())?));
                let mut left = j.spec.max_output_bytes;
                for key in outputs.keys() {
                    contract::canonical(&format!("/{key}"))?;
                    let data = snapshot
                        .read(&Relative(key.clone()), left)?
                        .ok_or_else(denied)?
                        .data;
                    left -= data.len();
                    results.insert(key.clone(), data);
                }
            }
            Ok((exit, results))
        })();
        scratch.clean()?;
        run
    }
}
