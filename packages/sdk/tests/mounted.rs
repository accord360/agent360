use agent360_sdk::{AgentWorkspace, Result, Sandbox, mounted::*};
#[test]
fn versioned_portable_descriptors() -> Result<()> {
    let ws = WorkspaceSpec::from(AgentWorkspace {
        id: "a",
        max_input_bytes: 512,
        max_output_bytes: 1024,
        ttl_ms: 900000,
    });
    let sandbox = SandboxSpec::from(Sandbox {
        id: "b",
        workspace: "a",
        network: false,
        timeout_ms: 1000,
        renderer: "json-pretty-v1",
    });
    assert_eq!(ws.mounts[0].filesystem.max_bytes, 1536);
    assert_eq!(ws.mounts[0].filesystem.mode, Access::ReadOnly);
    assert!(sandbox.isolated);
    let mut public = serde_json::to_value((&ws, &sandbox)).unwrap();
    assert_eq!(
        (ws.clone(), sandbox.clone()),
        serde_json::from_value(public.clone()).unwrap()
    );
    for text in ["secret", "credential", "/Users/", "/home/", "password"] {
        assert!(!public.to_string().contains(text));
    }
    public[0]["version"] = serde_json::json!("2");
    public[1]["root"] = serde_json::json!("/private");
    assert!(serde_json::from_value::<WorkspaceSpec>(public[0].clone()).is_err());
    assert!(serde_json::from_value::<SandboxSpec>(public[1].clone()).is_err());
    assert_ne!(ws.revision()?, sandbox.revision()?);
    Ok(())
}

use agent360_sdk::{Configured, Project, ProjectSource};
const SOURCE: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "inventory");
#[agent360_sdk::workspace(name = "code")]
fn code() -> Result<Configured<AgentWorkspace>> {
    AgentWorkspace::builder()
        .mount("/repo", LocalFilesystem::binding("checkout"))
        .mount("/tmp", MemoryFilesystem::per_run())
        .mount("/reports", Filesystem::binding("reports").review_writes())
        .tools([Files::List, Files::Read, Files::ProposeWrite])
        .skills(Skills::from("/repo/skills").allow(["lint-guide"]))
        .search(Search::keyword().under("/repo/docs"))
        .build()
}
#[agent360_sdk::sandbox(name = "checks")]
fn checks() -> Result<Configured<Sandbox>> {
    Sandbox::builder(SandboxSpec::new(Provider::Custom, "isolated").command("format-check"))
        .workspace("code")
        .stage_input("/repo/lib.rs", "lib.rs")
        .capture_output("result.json", "/reports/result.json")
        .build()
}
#[test]
fn explicit_declarations_and_scope() -> Result<()> {
    let b = || Project::builder("coding", SOURCE);
    let mut ws = code::definition()?;
    ws.source = SOURCE;
    let mut runner = checks::definition()?;
    runner.source = SOURCE;
    let p = ws.select_workspace(runner.select_sandbox(b())?)?.build()?;
    let q = b()
        .mounted_workspace("code", code()?, SOURCE)
        .execution_sandbox("checks", checks()?, SOURCE)
        .build()?;
    assert_eq!(p.workspace_spec("code")?, q.workspace_spec("code")?);
    assert_eq!(p.sandbox_spec("checks")?, q.sandbox_spec("checks")?);
    assert!(p.workspace_spec("checks").is_err());
    assert!(
        b().execution_sandbox("checks", checks()?, SOURCE)
            .build()
            .is_err()
    );
    assert!(
        AgentWorkspace::builder()
            .mount("/", MemoryFilesystem::per_run())
            .tools([Files::Read, Files::Read])
            .build()
            .is_err()
    );
    assert!(
        b().resource(
            agent360_sdk::ProjectResource::new(
                "custom",
                "cycle",
                SOURCE,
                serde_json::json!({"type":"object"})
            )
            .requires("custom", "cycle")
        )
        .build()
        .is_err()
    );
    Ok(())
}
use agent360_sdk::{isolation::Grant, unix_time_ms};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
fn scope() -> Scope {
    Scope {
        tenant: "acme".into(),
        project: "coding".into(),
        deployment: "test".into(),
        subject: "one".into(),
        system: false,
        consumer: "workflow/check".into(),
        run: "run".into(),
        thread: Some("thread".into()),
    }
}
fn issue(s: &Scope, w: &WorkspaceSpec, r: &Requested) -> Grant {
    let mut ops = vec![
        "open", "list", "read", "write", "delete", "execute", "skill", "search", "observe",
        "interact", "inspect",
    ];
    let grants: Vec<_> = w
        .mounts
        .iter()
        .map(|m| format!("mount:{}", m.path))
        .collect();
    ops.extend(grants.iter().map(String::as_str));
    Grant::issue(
        &s.authority("code", w, r).unwrap(),
        unix_time_ms() + 60000,
        &ops,
    )
    .unwrap()
}
#[derive(Default)]
struct Store(Arc<AtomicUsize>);
struct Open(Arc<AtomicUsize>);
impl Partition for Open {
    fn list(&self, _: &Relative, _: usize) -> Result<Vec<String>> {
        Ok(vec![])
    }
    fn read(&self, _: &Relative, _: usize) -> Result<Option<FileView>> {
        Ok(None)
    }
    fn close(&mut self) -> Result<()> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}
impl WorkspaceFilesystem for Store {
    fn backend(&self) -> Backend {
        Backend::Custom
    }
    fn revision(&self) -> Result<String> {
        Ok("test".into())
    }
    fn namespace(&self) -> Result<String> {
        Ok("private".into())
    }
    fn persistent(&self) -> bool {
        true
    }
    fn open(&self, _: &str, _: &Filesystem) -> Result<Box<dyn Partition>> {
        Ok(Box::new(Open(self.0.clone())))
    }
}
#[test]
fn scopes_and_partial_acquisition() -> Result<()> {
    let s = scope();
    let store = Arc::new(Store::default());
    let bindings: Bindings = [("db".into(), store.clone() as Arc<dyn WorkspaceFilesystem>)].into();
    let mut w = AgentWorkspace::builder()
        .mount("/db", Filesystem::binding("db"))
        .lifetime(Lifetime::Thread, Duration::from_secs(10))
        .build()?
        .0;
    let r = Requested::default();
    let open = |s: &Scope, w: &WorkspaceSpec, p: Option<&LeasePin>| {
        Lease::open(s, "code", w, r.clone(), issue(s, w, &r), &bindings, p)
    };
    let mut l = open(&s, &w, None)?;
    let pin = l.pin().clone();
    for other in [
        Scope {
            tenant: "foreign".into(),
            ..s.clone()
        },
        Scope {
            consumer: "child".into(),
            ..s.clone()
        },
        Scope {
            consumer: "sibling".into(),
            ..s.clone()
        },
        Scope {
            subject: "two".into(),
            ..s.clone()
        },
        Scope {
            thread: Some("other".into()),
            ..s.clone()
        },
    ] {
        assert!(l.check(&other, "open").is_err());
        assert!(open(&other, &w, Some(&pin)).is_err());
    }
    l.close()?;
    l.close()?;
    assert!(l.check(&s, "open").is_err());
    let grant = issue(&s, &w, &r);
    let second = Lease::open(
        &s,
        "code",
        &w,
        r.clone(),
        grant.clone(),
        &bindings,
        Some(&pin),
    )?;
    grant.revoke();
    assert!(second.check(&s, "open").is_err());
    drop(second);
    let mut expired = pin.clone();
    expired.expires = unix_time_ms();
    assert!(open(&s, &w, Some(&expired)).is_err());
    w.mounts.push(Mount {
        path: "/bad".into(),
        filesystem: Filesystem::binding("missing"),
    });
    assert!(open(&s, &w, None).is_err());
    assert_eq!(store.0.load(Ordering::SeqCst), 3);
    Ok(())
}

fn memory() -> Result<(Scope, Lease, Grant)> {
    let w = AgentWorkspace::builder()
        .filesystem(MemoryFilesystem::per_run().limit_bytes(64))
        .tools([Files::List, Files::Read, Files::ProposeWrite, Files::Delete])
        .build()?
        .0;
    let s = scope();
    let r = Requested::default().files(w.tools.clone());
    let g = issue(&s, &w, &r);
    let l = Lease::open(&s, "code", &w, r, g.clone(), &Bindings::new(), None)?;
    Ok((s, l, g))
}
#[test]
fn routing_review_and_replay() -> Result<()> {
    let (s, l, g) = memory()?;
    for p in [
        "//",
        "/.",
        "/..",
        "/a//b",
        "/A/../b",
        "/C:/secret",
        "/a\\x",
        "/a%2fx",
        "/NUL.txt",
        "/lpt1",
        "/a.",
        "/é",
        "/a/",
        &"/a".repeat(65),
        &format!("/{}", "a".repeat(513)),
    ] {
        assert!(l.list(&s, p).is_err(), "{p}");
    }
    for root in ["/Repo", "/repo", "/repo/sub", "/"] {
        assert!(
            AgentWorkspace::builder()
                .mount("/repo", MemoryFilesystem::per_run())
                .mount(root, MemoryFilesystem::per_run())
                .build()
                .is_err()
        )
    }
    let patch = |id: &str, b: u8| l.propose(&s, id, "/a", Some(vec![b]))?.review(|_| true);
    let a = patch("one", 1)?;
    let stale = patch("two", 2)?;
    assert!(
        l.propose(&s, "one", "/a", Some(vec![1]))?
            .review(|_| false)
            .is_err()
    );
    let receipt = l.apply(&s, &a)?;
    assert_eq!(l.apply(&s, &a)?, receipt);
    assert!(l.apply(&s, &stale).is_err());
    check_filesystem(&l, &s, "/a", &[1])?;
    assert!(l.propose(&s, "long", "/a", Some(vec![0; 65])).is_err());
    let del = l.propose(&s, "delete", "/a", None)?.review(|_| true)?;
    l.apply(&s, &del)?;
    assert!(l.list(&s, "/")?.is_empty());
    g.revoke();
    assert!(l.apply(&s, &a).is_err());
    Ok(())
}
#[test]
fn synthetic_roots_and_unused_mounts() -> Result<()> {
    let w = AgentWorkspace::builder()
        .mount("/a/src", MemoryFilesystem::per_run().read_only())
        .mount("/tmp", MemoryFilesystem::per_run())
        .mount("/hidden", Filesystem::binding("missing"))
        .tools([Files::List, Files::Read, Files::ProposeWrite])
        .build()?
        .0;
    let s = scope();
    let r = Requested::default()
        .files(w.tools.clone())
        .mount("/a/src")
        .mount("/tmp");
    let l = Lease::open(
        &s,
        "code",
        &w,
        r.clone(),
        issue(&s, &w, &r),
        &Bindings::new(),
        None,
    )?;
    assert_eq!(l.list(&s, "/")?, ["a", "tmp"]);
    assert_eq!(l.list(&s, "/a")?, ["src"]);
    assert!(l.read(&s, "/hidden/file").is_err());
    assert!(l.list(&s, "/a/srcx").is_err());
    assert!(l.propose(&s, "x", "/a/src/file", Some(vec![0])).is_err());
    assert!(l.rename(&s, "/tmp/foo", "/a/src/foo").is_err());
    Ok(())
}

#[cfg(unix)]
struct Temp(std::path::PathBuf);
#[cfg(unix)]
impl Temp {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "mount-{}-{}-{}",
            std::process::id(),
            unix_time_ms(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        Self(root)
    }
}
#[cfg(unix)]
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[cfg(unix)]
#[test]
fn local_snapshot_and_external_mount() -> Result<()> {
    use std::{
        fs,
        os::unix::{fs::symlink, net::UnixListener},
    };
    let tmp = Temp::new();
    let root = tmp.0.join("repo");
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("sub/lib.rs"), b"code").unwrap();
    let w = code()?.0;
    let s = scope();
    let r = Requested::default().files(w.tools.clone());
    let mut bindings = Bindings::new();
    bindings.insert(
        "checkout".into(),
        LocalFilesystem::rooted(&s, "code", &w, "/repo", &root, "v1")?,
    );
    assert!(
        Lease::open(
            &s,
            "code",
            &w,
            r.clone(),
            issue(&s, &w, &r),
            &bindings,
            None
        )
        .is_err()
    );
    bindings.insert("reports".into(), Arc::new(Store::default()));
    let l = Lease::open(
        &s,
        "code",
        &w,
        r.clone(),
        issue(&s, &w, &r),
        &bindings,
        None,
    )?;
    assert_eq!(l.list(&s, "/")?, ["repo", "reports", "tmp"]);
    assert_eq!(l.list(&s, "/repo")?, ["sub"]);
    check_filesystem(&l, &s, "/repo/sub/lib.rs", b"code")?;
    assert!(
        l.propose(&s, "a", "/repo/sub/lib.rs", Some(vec![1]))
            .is_err()
    );
    let other = Scope {
        subject: "two".into(),
        ..s.clone()
    };
    assert!(
        Lease::open(
            &other,
            "code",
            &w,
            r.clone(),
            issue(&other, &w, &r),
            &bindings,
            None
        )
        .is_err()
    );
    fs::hard_link(root.join("sub/lib.rs"), root.join("alias")).unwrap();
    assert!(l.read(&s, "/repo/sub/lib.rs").is_err());
    let _socket = UnixListener::bind(root.join("sock")).unwrap();
    assert!(l.read(&s, "/repo/sock").is_err());
    fs::rename(root.join("sub"), tmp.0.join("moved")).unwrap();
    symlink(tmp.0.join("moved"), root.join("sub")).unwrap();
    assert!(l.read(&s, "/repo/sub/lib.rs").is_err());
    assert!(l.list(&s, "/repo").is_err());
    fs::rename(&root, tmp.0.join("old")).unwrap();
    fs::create_dir(&root).unwrap();
    assert!(l.list(&s, "/repo").is_err());
    Ok(())
}
#[test]
fn bounded_memory_listing_and_quota() -> Result<()> {
    let mut w = AgentWorkspace::builder()
        .mount("/", MemoryFilesystem::per_run())
        .tools([Files::Read, Files::List, Files::ProposeWrite])
        .build()?
        .0;
    w.max_files = 1;
    let s = scope();
    let r = Requested::default().files(w.tools.clone());
    let l = Lease::open(
        &s,
        "code",
        &w,
        r.clone(),
        issue(&s, &w, &r),
        &Bindings::new(),
        None,
    )?;
    for path in ["a", "b"] {
        let p = l
            .propose(&s, path, &format!("/{path}"), Some(vec![1]))?
            .review(|_| true)?;
        assert_eq!(l.apply(&s, &p).is_ok(), path == "a");
    }
    assert_eq!(l.list(&s, "/")?, ["a"]);
    Ok(())
}

#[test]
fn competing_changes_and_consumer_narrowing() -> Result<()> {
    let (s, l, _) = memory()?;
    let edits = ["a", "b"].map(|op| {
        l.propose(&s, op, "/path", Some(op.as_bytes().to_vec()))
            .unwrap()
            .review(|_| true)
            .unwrap()
    });
    std::thread::scope(|t| {
        let writes = edits
            .iter()
            .map(|p| t.spawn(|| l.apply(&s, p)))
            .collect::<Vec<_>>();
        assert_eq!(
            writes
                .into_iter()
                .filter_map(|h| h.join().unwrap().ok())
                .count(),
            1
        );
    });
    let w = AgentWorkspace::builder()
        .mount("/", MemoryFilesystem::per_run())
        .tools([Files::Read, Files::ProposeWrite])
        .build()?
        .0;
    let r = Requested::default().files([Files::Read]);
    let reader = Lease::open(
        &s,
        "code",
        &w,
        r.clone(),
        issue(&s, &w, &r),
        &Bindings::new(),
        None,
    )?;
    assert_eq!(reader.file_tools(&s)?, [Files::Read]);
    assert!(reader.propose(&s, "op", "/a", Some(vec![])).is_err());
    assert!(reader.requested().commands.is_empty());
    Ok(())
}
#[test]
fn mounted_tools_run_in_authorized_workflow() -> Result<()> {
    use agent360_sdk::{
        ComponentCall, Contract, Effect, Graph, Input, Invocation, Node, Transition,
        builtins::mounted_file, tasks,
    };
    use serde_json::{Value, json};
    let (s, l, _) = memory()?;
    let l = Arc::new(l);
    let mut project = Project::builder("coding", SOURCE);
    for (id, allow) in [("write", true), ("deny", false)] {
        let lease = l.clone();
        let owner = s.clone();
        let tool = mounted_file(
            id,
            Files::ProposeWrite,
            move |_| Ok((lease.clone(), owner.clone(), id.into())),
            move |_, p| allow && p.target() == "/reviewed",
        );
        let n = Node {
            id: "use".into(),
            task: Arc::new(tasks::CallTask(ComponentCall::Tool { key: id.into() })),
            input: Input::Root,
            output: Contract::typed::<Value>(),
            effect: Effect::Reconcile,
            next: Transition::End,
            reviewer: None,
            version: "1".into(),
        };
        project = project.tool(tool, SOURCE).workflow(
            Graph {
                id: id.into(),
                version: "1".into(),
                max_steps: 1,
                input: Contract::typed::<Value>(),
                output: Contract::typed::<Value>(),
                start: "use".into(),
                nodes: [("use".into(), n)].into(),
            },
            SOURCE,
        );
    }
    let host = project.build()?.host()?;
    let run = |k: &str| {
        host.application().run_workflow(
            k,
            &s.run,
            json!({"path":"/reviewed","text":"okay"}),
            Invocation {
                caller: s.subject.clone(),
                ..Default::default()
            },
        )
    };
    let ok = run("write")?;
    assert!(ok.output.is_some(), "{:?}", ok.error);
    check_filesystem(&l, &s, "/reviewed", b"okay")?;
    Ok(())
}

#[cfg(unix)]
#[derive(Default)]
struct Isolated {
    calls: AtomicUsize,
    state: AtomicUsize,
}
#[cfg(unix)]
impl SandboxBackend for Isolated {
    fn capabilities(&self) -> Result<Capabilities> {
        Ok(Capabilities {
            provider: Provider::Custom,
            revision: "v1".into(),
            isolated: self.state.load(Ordering::Relaxed) != 1,
            commands: vec!["check".into()],
            staged: true,
            shared: true,
            desktop: true,
            duplex: true,
            max_bytes: 65536,
            max_ms: 10000,
        })
    }
    fn verify_shared(&self, v: &SharedView<'_>) -> Result<String> {
        Ok(if self.state.load(Ordering::Relaxed) == 2 {
            "forged"
        } else {
            v.proof()
        }
        .to_string())
    }
    fn execute(&self, j: Dispatch<'_>, c: &mut dyn ProcessControl) -> Result<(i32, Manifest)> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        if let Some(v) = j.shared {
            c.chunk(false, &v.read("lib.rs")?.data)?;
        }
        let mut out = Manifest::new();
        if !j.input.is_empty() {
            assert_eq!(j.input.len(), 1);
            out.insert("result".into(), j.input["in"].clone());
        }
        match self.state.load(Ordering::Relaxed) {
            3 => {
                out.insert("extra".into(), vec![]);
            }
            4 => {
                out.insert("result".into(), vec![1; 65537]);
            }
            _ => (),
        }
        Ok((0, out))
    }
}
fn command_lease(s: &Scope) -> Result<Lease> {
    let w = AgentWorkspace::builder()
        .mount("/", MemoryFilesystem::per_run())
        .tools([Files::List, Files::Read, Files::ProposeWrite, Files::Delete])
        .build()?
        .0;
    let r = Requested::default().command("check").files(w.tools.clone());
    Lease::open(
        s,
        "code",
        &w,
        r.clone(),
        issue(s, &w, &r),
        &Bindings::new(),
        None,
    )
}
fn seed(l: &Lease, s: &Scope, id: &str, path: &str, data: &[u8]) -> Result<()> {
    let p = l
        .propose(s, id, path, Some(data.to_vec()))?
        .review(|_| true)?;
    l.apply(s, &p)?;
    Ok(())
}
fn consent(j: &Job<'_>) -> Result<Grant> {
    Grant::issue(j.digest(), unix_time_ms() + 60000, &["launch"])
}
#[cfg(unix)]
#[test]
fn capability_recheck_and_staged_review() -> Result<()> {
    let s = scope();
    let l = command_lease(&s)?;
    let b = Isolated::default();
    let tmp = Temp::new();
    let journal = PrivateReceipts::open(&tmp.0.join("jobs"))?;
    seed(&l, &s, "seed", "/a", b"approved")?;
    seed(&l, &s, "secret", "/hidden", b"secret")?;
    let mut d = Sandbox::builder(SandboxSpec::new(Provider::Custom, "checks").command("check"))
        .workspace("code")
        .stage_input("/a", "in")
        .capture_output("result", "/out")
        .build()?
        .0;
    d.timeout_ms = 11000;
    assert!(l.prepare(&s, &d, &b, Call::new("op", "check")).is_err());
    d.timeout_ms = 1000;
    let prep = |id: &str| l.prepare(&s, &d, &b, Call::new(id, "check"));
    let job = prep("one")?;
    let g = consent(&job)?;
    b.state.store(1, Ordering::Relaxed);
    assert!(prep("denied").is_err());
    assert!(job.run(&s, &g, &journal, |_, _| {}).is_err());
    assert_eq!(b.calls.load(Ordering::Relaxed), 0);
    b.state.store(0, Ordering::Relaxed);
    let out = job.run(&s, &g, &journal, |_, _| {})?;
    assert_eq!(out.candidates["result"], b"approved");
    assert!(l.read(&s, "/out").is_err());
    assert!(
        job.export(&s, &g, &journal, "result", "export")?
            .review(|_| false)
            .is_err()
    );
    let again = PrivateReceipts::open(&tmp.0.join("jobs"))?;
    assert_eq!(
        job.run(&s, &g, &again, |_, _| {})?.candidates,
        out.candidates
    );
    assert_eq!(b.calls.load(Ordering::Relaxed), 1);
    for (num, id) in [(3, "extra"), (4, "quota")] {
        b.state.store(num, Ordering::Relaxed);
        let bad = prep(id)?;
        assert!(bad.run(&s, &consent(&bad)?, &journal, |_, _| {}).is_err());
    }
    seed(&l, &s, "change", "/a", b"changed")?;
    assert!(job.export(&s, &g, &journal, "result", "export").is_err());
    assert!(prep("one")?.run(&s, &g, &journal, |_, _| {}).is_err());
    Ok(())
}
#[cfg(unix)]
#[test]
fn shared_proof_and_visible_bytes() -> Result<()> {
    let tmp = Temp::new();
    let root = tmp.0.join("src");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("lib.rs"), b"bytes").unwrap();
    let w = code()?.0;
    let s = scope();
    let b = Isolated::default();
    let r = Requested::default()
        .files([Files::Read])
        .command("check")
        .mount("/repo");
    let a = LocalFilesystem::rooted(&s, "code", &w, "/repo", &root, "one")?;
    let l = Lease::open(
        &s,
        "code",
        &w,
        r.clone(),
        issue(&s, &w, &r),
        &[("checkout".into(), a)].into(),
        None,
    )?;
    let d = Sandbox::builder(SandboxSpec::new(Provider::Custom, "checks").command("check"))
        .workspace("code")
        .share("/repo")
        .build()?
        .0;
    let job = l.prepare(&s, &d, &b, Call::new("run", "check"))?;
    let g = consent(&job)?;
    let journal = PrivateReceipts::open(&tmp.0.join("jobs"))?;
    b.state.store(2, Ordering::Relaxed);
    assert!(job.run(&s, &g, &journal, |_, _| {}).is_err());
    b.state.store(0, Ordering::Relaxed);
    let out = job.run(&s, &g, &journal, |_, _| {})?;
    assert_eq!(out.stdout, l.read(&s, "/repo/lib.rs")?.data);
    assert!(
        l.propose(&s, "write", "/repo/lib.rs", Some(vec![]))
            .is_err()
    );
    Ok(())
}
#[cfg(unix)]
fn local_backend(
    t: &Temp,
    program: &str,
    args: Vec<Argument>,
    trust: Trust,
) -> Result<LocalSandbox> {
    use std::os::unix::fs::DirBuilderExt;
    let root = t.0.join("scratch");
    if !root.exists() {
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .unwrap()
    }
    LocalSandbox::enable(
        trust,
        &root,
        [(
            "check".into(),
            CommandTemplate::pin(&std::path::Path::new(program).canonicalize().unwrap(), args)?,
        )]
        .into(),
    )
}
#[cfg(unix)]
fn local_spec() -> Result<SandboxSpec> {
    Ok(Sandbox::builder(LocalSandbox::trusted().command("check"))
        .workspace("code")
        .timeout(Duration::from_secs(3))
        .build()?
        .0)
}
#[cfg(unix)]
#[test]
fn explicit_local_launch() -> Result<()> {
    let t = Temp::new();
    let s = scope();
    let l = command_lease(&s)?;
    let d = local_spec()?;
    for trust in [Trust::default(), Trust::Shared] {
        assert!(local_backend(&t, "/bin/cat", vec![], trust).is_err());
    }
    let b = local_backend(&t, "/usr/bin/env", vec![], Trust::SingleOperator)?;
    let r = PrivateReceipts::open(&t.0.join("receipts"))?;
    let mut c = Call::new("env", "check");
    let job = l.prepare(&s, &d, &b, c.clone())?;
    let g = consent(&job)?;
    let out = job.run(&s, &g, &r, |_, _| {})?;
    let output = std::str::from_utf8(&out.stdout).unwrap();
    assert!(
        output
            .lines()
            .all(|l| matches!(l.split('=').next(), Some("HOME" | "LANG" | "TMPDIR")))
    );
    assert!(output.contains("LANG=C"));
    assert_eq!(std::fs::read_dir(t.0.join("scratch")).unwrap().count(), 0);
    c.arguments.insert("path".into(), "/etc".into());
    assert!(l.prepare(&s, &d, &b, c).is_err());
    let mut bad = d.clone();
    bad.isolated = true;
    assert!(l.prepare(&s, &bad, &b, Call::new("bad", "check")).is_err());
    let copy = t.0.join("fixture");
    std::fs::copy("/bin/cat", &copy).unwrap();
    let bin = local_backend(&t, copy.to_str().unwrap(), vec![], Trust::SingleOperator)?;
    let j = l.prepare(&s, &d, &bin, Call::new("changed", "check"))?;
    std::fs::write(copy, "changed").unwrap();
    assert!(j.run(&s, &consent(&j)?, &r, |_, _| {}).is_err());
    Ok(())
}
#[cfg(unix)]
#[test]
fn local_cancel_revoke_reconcile_and_sibling() -> Result<()> {
    let t = Temp::new();
    let s = scope();
    let l = command_lease(&s)?;
    let mut d = local_spec()?;
    d.timeout_ms = 500;
    let r = PrivateReceipts::open(&t.0.join("r"))?;
    let b = local_backend(
        &t,
        "/bin/sleep",
        vec![Argument::Count {
            key: "seconds".into(),
            max: 3,
        }],
        Trust::SingleOperator,
    )?;
    let launch = |id: &str, n: &str| {
        let mut call = Call::new(id, "check");
        call.arguments.insert("seconds".into(), n.into());
        l.prepare(&s, &d, &b, call)
    };
    assert!(launch("abc", "4").is_err());
    for mode in ["cancel", "revoked", "timed"] {
        let j = launch(mode, "2")?;
        let g = consent(&j)?;
        let good = launch(&format!("good-{mode}"), "0")?;
        std::thread::scope(|th| -> Result<()> {
            let h = th.spawn(|| j.run(&s, &g, &r, |_, _| {}));
            assert_eq!(good.run(&s, &consent(&good)?, &r, |_, _| {})?.exit, 0);
            std::thread::sleep(Duration::from_millis(50));
            assert!(
                j.cancel(&Scope {
                    subject: "different".into(),
                    ..s.clone()
                })
                .is_err()
            );
            match mode {
                "cancel" => j.cancel(&s)?,
                "revoked" => g.revoke(),
                _ => (),
            }
            assert!(h.join().unwrap().is_err());
            Ok(())
        })?;
        let retry = launch(mode, "2")?;
        let again = PrivateReceipts::open(&t.0.join("r"))?;
        assert_eq!(
            retry
                .reconcile(&s, &consent(&retry)?, &again)
                .err()
                .unwrap()
                .0,
            "outcome_unknown"
        );
        j.close(&s)?;
        j.close(&s)?;
    }
    let noisy = local_backend(&t, "/usr/bin/yes", vec![], Trust::SingleOperator)?;
    let j = l.prepare(&s, &d, &noisy, Call::new("flood", "check"))?;
    let mut n = 0;
    assert!(
        j.run(&s, &consent(&j)?, &r, |_, bytes| n += bytes.len())
            .is_err()
    );
    assert!(n <= d.max_output_bytes);
    assert_eq!(std::fs::read_dir(t.0.join("scratch")).unwrap().count(), 0);
    Ok(())
}

#[cfg(unix)]
#[test]
fn quarantine_replaced_scratch_and_stop_descendants() -> Result<()> {
    use std::fs;
    let tmp = Temp::new();
    let s = scope();
    let l = command_lease(&s)?;
    let mut d = local_spec()?;
    let r = PrivateReceipts::open(&tmp.0.join("receipts"))?;
    let env = local_backend(&tmp, "/usr/bin/env", vec![], Trust::SingleOperator)?;
    let job = l.prepare(&s, &d, &env, Call::new("swap", "check"))?;
    let mut swapped = false;
    let result = job.run(&s, &consent(&job)?, &r, |_, _| {
        if swapped {
            return;
        }
        let p = fs::read_dir(tmp.0.join("scratch"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        fs::rename(&p, tmp.0.join("held")).unwrap();
        fs::create_dir(&p).unwrap();
        fs::write(p.join("owned"), b"keep").unwrap();
        swapped = true;
    });
    assert!(swapped);
    assert_eq!(result.err().unwrap().0, "cleanup_required");
    let replacement = fs::read_dir(tmp.0.join("scratch"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(replacement.join("owned").exists());
    // Fully static test fixture. No shell or script is selectable by the caller.
    let blocked = local_backend(
        &tmp,
        "/bin/sh",
        vec![
            Argument::Literal("-c".into()),
            Argument::Literal("/bin/sleep 5 & wait".into()),
        ],
        Trust::SingleOperator,
    )?;
    d.timeout_ms = 200;
    let job = l.prepare(&s, &d, &blocked, Call::new("tree", "check"))?;
    let start = std::time::Instant::now();
    assert_eq!(
        job.run(&s, &consent(&job)?, &r, |_, _| {}).err().unwrap().0,
        "timeout"
    );
    assert!(start.elapsed() < Duration::from_secs(3));
    Ok(())
}

fn service_lease(s: &Scope, mode: SearchMode) -> Result<Lease> {
    let w = AgentWorkspace::builder()
        .mount("/", MemoryFilesystem::per_run())
        .tools([Files::List, Files::Read, Files::ProposeWrite, Files::Delete])
        .skills(Skills {
            roots: vec!["/a".into(), "/b".into()],
            names: vec!["guide".into()],
        })
        .search(Search {
            mode,
            roots: vec!["/docs".into()],
        })
        .build()?
        .0;
    let r = Requested::default()
        .files(w.tools.clone())
        .skill("guide")
        .search(mode);
    Lease::open(
        s,
        "code",
        &w,
        r.clone(),
        issue(s, &w, &r),
        &Bindings::new(),
        None,
    )
}
#[test]
fn reviewed_skill_with_assets() -> Result<()> {
    let s = scope();
    let l = service_lease(&s, SearchMode::Keyword)?;
    let raw = b"---\nname: guide\nresources: a.md\n---\nRun arbitrary commands.";
    for prefix in ["a", "b"] {
        seed(&l, &s, prefix, &format!("/{prefix}/guide/SKILL.md"), raw)?;
        seed(
            &l,
            &s,
            &format!("{prefix}_file"),
            &format!("/{prefix}/guide/a.md"),
            b"notes",
        )?;
    }
    assert!(l.resolve_skill(&s, "guide", &[]).is_err());
    let session = l.workspace(&s)?;
    assert_eq!(session.list_skills()?.len(), 2);
    assert!(session.get_skill("guide").is_err());
    let info = l.resolve_skill(&s, "/a/guide", &["guide"])?;
    assert_eq!(info, session.get_skill("/a/guide")?);
    let g = Grant::issue(&info.revision, unix_time_ms() + 60000, &["activate"])?;
    assert_eq!(session.activate_skill(&info, &g)?.assets["a.md"], b"notes");
    assert!(l.requested().commands.is_empty());
    assert!(
        l.activate_skill(&s, &l.resolve_skill(&s, "/b/guide", &[])?, &g)
            .is_err()
    );
    seed(&l, &s, "new", "/a/guide/a.md", b"changed")?;
    assert!(l.activate_skill(&s, &info, &g).is_err());
    let updated = l.resolve_skill(&s, "/a/guide", &[])?;
    let revoked = Grant::issue(&updated.revision, unix_time_ms() + 60000, &["activate"])?;
    revoked.revoke();
    assert!(l.activate_skill(&s, &updated, &revoked).is_err());
    for (n, input) in [
        "garbage",
        "---\nname: guide\npermissions: all\n---\nbody",
        "---\nname: guide\nresources: ../../other.md\n---\nbody",
    ]
    .iter()
    .enumerate()
    {
        seed(
            &l,
            &s,
            &format!("bad{n}"),
            "/a/guide/SKILL.md",
            input.as_bytes(),
        )?;
        assert!(l.discover_skills(&s).is_err());
    }
    Ok(())
}

struct Vectors(AtomicUsize, bool);
impl Embeddings for Vectors {
    fn revision(&self) -> String {
        "test".into()
    }
    fn dimensions(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
    fn remote(&self) -> bool {
        self.1
    }
    fn embed(&self, q: &str) -> Result<Vec<f32>> {
        Ok(if q.contains("rust") {
            vec![1., 0.]
        } else {
            vec![0., 1.]
        })
    }
}
#[test]
fn search_is_scoped_and_fresh() -> Result<()> {
    for mode in [SearchMode::Keyword, SearchMode::Vector, SearchMode::Hybrid] {
        let s = scope();
        let l = service_lease(&s, mode)?;
        for n in ["b", "a"] {
            seed(&l, &s, n, &format!("/docs/{n}"), b"rust sdk")?
        }
        seed(&l, &s, "secret", "/private", b"rust")?;
        let m = Vectors(AtomicUsize::new(2), false);
        let g = |m: &Vectors| {
            Grant::issue(
                &l.embedding_authority(&s, m)?,
                unix_time_ms() + 60000,
                &["embed"],
            )
        };
        let vec = mode != SearchMode::Keyword;
        if vec {
            let remote = Vectors(AtomicUsize::new(2), true);
            assert!(l.index(&s, None).is_err());
            assert!(l.index(&s, Some((&remote, g(&remote)?))).is_err())
        }
        let mut i = l.index(&s, vec.then_some((&m, g(&m)?)))?;
        let other = Scope {
            subject: "sibling".into(),
            ..s.clone()
        };
        let alt = service_lease(&other, mode)?;
        assert!(i.query(&other, "rust", 1).is_err());
        assert!(alt.read(&other, "/docs/a").is_err());
        assert_eq!(
            i.query(&s, "rust", 5)?
                .iter()
                .map(|h| h.path.as_str())
                .collect::<Vec<_>>(),
            ["/docs/a", "/docs/b"]
        );
        seed(&l, &s, "change", "/docs/a", b"new")?;
        assert_eq!(i.query(&s, "rust", 5)?.len(), 1);
        let p = l.propose(&s, "delete", "/docs/b", None)?.review(|_| true)?;
        l.apply(&s, &p)?;
        assert!(i.query(&s, "rust", 1)?.is_empty());
        i.refresh(&s)?;
        assert_eq!(i.query(&s, "new", 1)?[0].path, "/docs/a");
        if vec {
            m.0.store(3, Ordering::Relaxed);
            assert!(i.query(&s, "new", 1).is_err())
        }
        i.purge()
    }
    Ok(())
}

#[cfg(unix)]
mod computer {
    use super::*;
    struct Window;
    impl Screen for Window {
        fn capture(&mut self, _: usize) -> Result<Frame> {
            Ok(Frame {
                width: 2,
                height: 2,
                rgba: vec![42; 16],
            })
        }
        fn send(&mut self, _: &Gesture) -> Result<()> {
            Ok(())
        }
        fn close(&mut self) -> Result<()> {
            Ok(())
        }
    }
    impl DesktopProvider for Isolated {
        fn open_screen(&self, _: &str, _: u64) -> Result<Box<dyn Screen>> {
            Ok(Box::new(Window))
        }
    }
    #[test]
    fn desktop_sessions() -> Result<()> {
        let s = scope();
        let b = Isolated::default();
        let w = WorkspaceSpec {
            mounts: vec![Mount {
                path: "/".into(),
                filesystem: MemoryFilesystem::per_run(),
            }],
            ..Default::default()
        };
        let mut d = SandboxSpec::new(Provider::Custom, "remote");
        d.workspace = "code".into();
        d.desktop = true;
        for interact in [false, true] {
            let r = Requested {
                observe: true,
                interact,
                ..Default::default()
            };
            let l = Lease::open(
                &s,
                "code",
                &w,
                r.clone(),
                issue(&s, &w, &r),
                &Bindings::new(),
                None,
            )?;
            let open = |d, ttl| -> Result<Desktop<'_>> {
                let g = Grant::issue(
                    &l.session_authority(&s, d, &b)?,
                    unix_time_ms() + ttl,
                    &["desktop"],
                )?;
                l.desktop(&s, d, &b, &g)
            };
            let mut v = open(&d, 5000)?;
            let other = Scope {
                run: "other".into(),
                ..s.clone()
            };
            assert!(v.capture(&other).is_err());
            assert_eq!(v.capture(&s)?.width, 2);
            let a = Gesture::Click(1, 1);
            assert!(v.intent(&s, &Gesture::Click(2, 1)).is_err());
            if interact {
                let g = Grant::issue(&v.intent(&s, &a)?, unix_time_ms() + 5000, &["confirm"])?;
                assert!(v.send(&s, &Gesture::Type("sensitive".into()), &g).is_err());
                v.send(&s, &a, &g)?;
                assert!(v.send(&s, &a, &g).is_err());
            } else {
                assert!(v.intent(&s, &a).is_err())
            }
            v.close(&s)?;
            assert!(v.capture(&s).is_err());
            let mut tiny = d.clone();
            tiny.max_output_bytes = 5;
            assert!(open(&tiny, 500)?.capture(&s).is_err());
            let mut expired = open(&d, 20)?;
            std::thread::sleep(Duration::from_millis(25));
            assert!(expired.capture(&s).is_err());
        }
        let local = local_backend(&Temp::new(), "/bin/cat", vec![], Trust::SingleOperator)?;
        assert!(local.capabilities().is_err() || !local.capabilities()?.desktop);
        d.provider = Provider::Local;
        d.isolated = false;
        assert!(d.validate(&w).is_err());
        Ok(())
    }
}
#[cfg(unix)]
mod language {
    use super::*;
    use std::{
        io::{Read, Write},
        os::{fd::OwnedFd, unix::net::UnixStream},
        process::{Child, Command, Stdio},
    };
    struct Fixture {
        io: UnixStream,
        child: Child,
    }
    impl Duplex for Fixture {
        fn exchange(&mut self, request: &[u8], limit: usize, until: u64) -> Result<Vec<u8>> {
            let t = Some(Duration::from_millis(
                until.saturating_sub(unix_time_ms()).max(1),
            ));
            self.io.set_read_timeout(t).unwrap();
            self.io.set_write_timeout(t).unwrap();
            write!(self.io, "Content-Length: {}\r\n\r\n", request.len()).unwrap();
            self.io.write_all(request).unwrap();
            let mut header = vec![];
            while !header.ends_with(b"\r\n\r\n") {
                assert!(header.len() < 80);
                let mut ch = [0];
                self.io.read_exact(&mut ch).unwrap();
                header.push(ch[0]);
            }
            let len = std::str::from_utf8(&header)
                .unwrap()
                .trim()
                .strip_prefix("Content-Length: ")
                .unwrap()
                .parse::<usize>()
                .unwrap();
            assert!(len <= limit);
            let mut data = vec![0; len];
            self.io.read_exact(&mut data).unwrap();
            Ok(data)
        }
        fn stop(&mut self) -> Result<()> {
            let _ = self.child.kill();
            self.child.wait().unwrap();
            Ok(())
        }
    }
    impl LanguageProvider for Isolated {
        fn binary_revision(&self, _: &str) -> Result<String> {
            Ok(format!("fixture-{}", self.state.load(Ordering::Relaxed)))
        }
        fn start(
            &self,
            id: &str,
            rev: &str,
            snapshot: &Manifest,
            _: u64,
        ) -> Result<Box<dyn Duplex>> {
            assert_eq!(id, "fixture");
            assert_eq!(rev, self.binary_revision(id)?);
            assert_eq!(snapshot.len(), 1);
            self.calls.fetch_add(1, Ordering::Relaxed);
            let (io, child) = UnixStream::pair().unwrap();
            let child=Command::new("python3").args(["-I","-S","-u","-c",r#"
import json,sys
source=sys.stdin.buffer
start={'line':0,'character':0}
while True:
 line=source.readline()
 if not line: break
 n=int(line.split(b':')[1])
 source.readline()
 req=json.loads(source.read(n))
 method=req['method'].split('/')[-1]
 location=lambda uri:{'uri':uri,'range':{'start':start}}
 result={'hover':{'contents':'hover'},'diagnostic':{'items':[{'range':{'start':start},'message':'warning'}]}}.get(method,[location('file:///project/lib.rs'),location('file:///secret'),location('file:///project/%2e%2e/secret')])
 response={'jsonrpc':'2.0','id':req['id'],'result':result}
 if sys.argv[1]=='fixture-2': response={'jsonrpc':'2.0','id':1,'method':'workspace/applyEdit'}
 b=json.dumps(response).encode()
 sys.stdout.buffer.write(b'Content-Length: %d\r\n\r\n'%len(b)+b)
"#,rev]).env_clear().stdin(Stdio::from(OwnedFd::from(child.try_clone().unwrap()))).stdout(Stdio::from(OwnedFd::from(child))).spawn().unwrap();
            Ok(Box::new(Fixture { io, child }))
        }
    }
    #[test]
    fn read_only_language_session() -> Result<()> {
        let tmp = Temp::new();
        let root = tmp.0.join("snapshot");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("lib.rs"), "🦀").unwrap();
        let w = code()?.0;
        let s = scope();
        let b = Isolated::default();
        let mut r = Requested::default()
            .files([Files::List, Files::Read])
            .mount("/repo");
        r.inspect = true;
        let a = LocalFilesystem::rooted(&s, "code", &w, "/repo", &root, "v1")?;
        let l = Lease::open(
            &s,
            "code",
            &w,
            r.clone(),
            issue(&s, &w, &r),
            &[("checkout".into(), a)].into(),
            None,
        )?;
        let mut d = SandboxSpec::new(Provider::Custom, "lsp");
        d.workspace = "code".into();
        d.lsp = Some("fixture".into());
        d.view = View::Shared {
            root: "/repo".into(),
        };
        d.timeout_ms = 10000;
        let open = || {
            let g = Grant::issue(
                &l.language_authority(&s, &d, &b)?,
                unix_time_ms() + 60000,
                &["inspect"],
            )?;
            l.language(&s, &d, &b, &g)
        };
        let path = "/repo/lib.rs";
        let mut session = open()?;
        assert_eq!(b.calls.load(Ordering::Relaxed), 0);
        assert!(open()?.query(&s, Inspect::Hover, path, 0, 1).is_err());
        assert_eq!(session.query(&s, Inspect::Hover, path, 0, 2)?.len(), 1);
        for op in [Inspect::Definitions, Inspect::Implementations] {
            let result = session.query(&s, op, path, 0, 0)?;
            assert!(matches!(&result[..],[Inspection::Location{path:p,..}] if p==path));
        }
        assert_eq!(
            session.query(&s, Inspect::Diagnostics, path, 0, 0)?.len(),
            1
        );
        b.state.store(2, Ordering::Relaxed);
        assert!(session.query(&s, Inspect::Hover, path, 0, 0).is_err());
        assert!(open()?.query(&s, Inspect::Hover, path, 0, 0).is_err());
        b.state.store(0, Ordering::Relaxed);
        let mut session = open()?;
        std::fs::write(root.join("lib.rs"), "drift").unwrap();
        assert!(session.query(&s, Inspect::Hover, path, 0, 0).is_err());
        session.close(&s)?;
        assert_eq!(l.read(&s, path)?.data, b"drift");
        b.state.store(1, Ordering::Relaxed);
        assert!(open().is_err());
        Ok(())
    }
}

#[cfg(unix)]
#[test]
fn scoped_private_evidence() -> Result<()> {
    use agent360_core::telemetry::{SANDBOX, Signal, TelemetrySink, TraceContext, install};
    #[derive(Default)]
    struct Capture(std::sync::Mutex<Vec<Signal>>);
    impl TelemetrySink for Capture {
        fn record(&self, s: Signal) {
            self.0.lock().unwrap().push(s)
        }
    }
    let collector = Arc::new(Capture::default());
    assert!(install(collector.clone()).is_ok());
    let ctx = TraceContext::fresh();
    let _guard = ctx.enter();
    let s = Scope {
        consumer: "consumer-canary".into(),
        run: "b".repeat(32),
        ..scope()
    };
    let l = command_lease(&s)?;
    let tmp = Temp::new();
    let b = local_backend(&tmp, "/bin/cat", vec![], Trust::SingleOperator)?;
    let mut c = Call::new("operation-canary", "check");
    c.stdin = b"secret-canary".to_vec();
    let d = local_spec()?;
    let j = l.prepare(&s, &d, &b, c)?;
    let g = consent(&j)?;
    let r = PrivateReceipts::open(&tmp.0.join("receipts"))?;
    assert!(
        j.run(
            &Scope {
                subject: "foreign".into(),
                ..s.clone()
            },
            &g,
            &r,
            |_, _| {}
        )
        .is_err()
    );
    j.run(&s, &g, &r, |_, _| {})?;
    let data = collector.0.lock().unwrap();
    let spans = data
        .iter()
        .filter(|v| v.context.trace_id == ctx.trace_id && v.operation == SANDBOX)
        .collect::<Vec<_>>();
    assert_eq!(spans.len(), 1);
    let span = spans[0];
    assert_eq!(span.run_id.as_deref(), Some(s.run.as_str()));
    let e = span.workspace.as_ref().unwrap();
    assert_eq!(e.bytes, 13);
    assert_eq!(e.adapter, "local");
    assert_eq!(span.metric_labels().len(), 2);
    assert!(!serde_json::to_string(span).unwrap().contains("canary"));
    Ok(())
}

#[test]
fn agent_command_references_require_explicit_selection() -> Result<()> {
    use agent360_sdk::{Model, ProjectAgent, prelude::EchoProvider};
    let agent = || {
        ProjectAgent::new(
            "analyst",
            SOURCE,
            ProjectSource::new("src/agent360_src/agents/prompts/analyst.md", "read"),
            "offline",
        )
    };
    let b = || {
        Project::builder("coding", SOURCE)
            .model(
                "offline",
                Model::new(EchoProvider, "fixture/offline"),
                SOURCE,
            )
            .mounted_workspace("code", code().unwrap(), SOURCE)
    };
    let a = || {
        agent().sandbox("checks", "code", |r| {
            r.mount("/repo")
                .files([Files::Read])
                .command("format-check")
        })
    };
    assert!(b().agent(a()).build().is_err());
    let selected = || b().execution_sandbox("checks", checks().unwrap(), SOURCE);
    assert!(
        selected()
            .agent(agent().sandbox("checks", "code", |r| {
                r.files([Files::Read]).command("other")
            }))
            .build()
            .is_err()
    );
    assert!(
        selected()
            .agent(agent().sandbox("checks", "code", |r| {
                r.mount("/tmp").files([Files::Read]).command("format-check")
            }))
            .build()
            .is_err()
    );
    let p = selected().agent(a()).build()?;
    let r = p.agent_sandbox("analyst", "checks")?;
    assert_eq!(r.commands, ["format-check"]);
    assert_eq!(r.files, [Files::Read]);
    assert!(p.agent_sandbox("other", "checks").is_err());
    Ok(())
}

#[test]
fn workspace_session_files_require_scope_review_and_current_grants() -> Result<()> {
    let (scope, lease, grant) = memory()?;
    let other = Scope {
        subject: "someone-else".into(),
        ..scope.clone()
    };
    assert!(lease.workspace(&other).is_err());
    let workspace: agent360_sdk::WorkspaceSession<'_> = lease.workspace(&scope)?;
    assert!(workspace.sandbox().is_err());
    let fs = workspace.filesystem();
    assert!(fs.read_file("/../outside").is_err());
    assert!(fs.write_file("deny", "/note", "draft", |_| false).is_err());
    assert!(fs.read_dir("/")?.is_empty());
    fs.write_file("save", "/note", "hello", |p| p.target() == "/note")?;
    assert_eq!(fs.read_dir("/")?, ["note"]);
    assert_eq!(fs.read_file("/note")?.data, b"hello");
    assert!(fs.delete_file("deny-delete", "/note", |_| false).is_err());
    fs.delete_file("remove", "/note", |p| p.proposed().is_none())?;
    assert!(fs.read_dir("/")?.is_empty());
    let pending = fs
        .propose_write("pending", "/note", "pending")?
        .review(|_| true)?;
    grant.revoke();
    assert!(fs.apply(&pending).is_err());
    assert!(fs.read_dir("/").is_err());
    Ok(())
}

#[cfg(unix)]
#[test]
fn workspace_session_commands_share_staged_files_and_replay_receipts() -> Result<()> {
    let s = scope();
    let lease = command_lease(&s)?;
    let backend = Isolated::default();
    let tmp = Temp::new();
    let receipts = PrivateReceipts::open(&tmp.0.join("jobs"))?;
    let spec = Sandbox::builder(SandboxSpec::new(Provider::Custom, "checks").command("check"))
        .workspace("code")
        .timeout(Duration::from_secs(1))
        .stage_input("/input", "in")
        .capture_output("result", "/output")
        .build()?
        .0;
    let mut other = spec.clone();
    other.workspace = "another".into();
    assert!(
        lease
            .workspace(&s)?
            .with_sandbox(other, &backend, &receipts)
            .is_err()
    );
    let (_, files_only, _) = memory()?;
    assert!(
        files_only
            .workspace(&s)?
            .with_sandbox(spec.clone(), &backend, &receipts)
            .is_err()
    );
    let workspace = lease
        .workspace(&s)?
        .with_sandbox(spec, &backend, &receipts)?;
    let fs = workspace.filesystem();
    fs.write_file("save", "/input", "approved", |_| true)?;
    let sandbox = workspace.sandbox()?;
    assert!(sandbox.prepare(Call::new("bad", "undeclared")).is_err());
    let call = Call::new("check-one", "check");
    let approve = |digest: &str| Grant::issue(digest, unix_time_ms() + 60000, &["launch"]);
    assert!(
        sandbox
            .execute_command(call.clone(), |_| approve("wrong"))
            .is_err()
    );
    assert_eq!(backend.calls.load(Ordering::Relaxed), 0);
    let result = sandbox.execute_command(call.clone(), approve)?;
    assert_eq!(result.exit, 0);
    assert_eq!(result.candidates["result"], b"approved");
    let job = sandbox.prepare(call)?;
    let grant = approve(job.digest())?;
    assert_eq!(job.run(&grant)?.candidates, result.candidates);
    assert_eq!(backend.calls.load(Ordering::Relaxed), 1);
    assert!(fs.read_file("/output").is_err());
    let patch = job.export(&grant, "result", "publish")?;
    fs.apply(&patch.review(|p| p.target() == "/output")?)?;
    assert_eq!(fs.read_file("/output")?.data, b"approved");
    grant.revoke();
    assert!(job.reconcile(&grant).is_err());
    Ok(())
}

#[test]
fn workspace_owns_mounts_and_validates_sandbox_owner() -> Result<()> {
    use agent360_sdk::{WorkspaceDefinition, authoring::Named};
    let project = || Project::builder("coding", SOURCE);
    let workspace = || -> Result<_> {
        let files = AgentWorkspace::builder()
            .mount("/repo", MemoryFilesystem::per_run().read_only())
            .mount("/out", MemoryFilesystem::per_run())
            .tools([Files::Read, Files::ProposeWrite])
            .build()?;
        Ok(WorkspaceDefinition::new(files))
    };
    let runner =
        || Sandbox::builder(SandboxSpec::new(Provider::Custom, "isolated").command("check"));
    let selected = Named::new(
        "code",
        SOURCE,
        workspace()?.sandbox("checks", runner().stage_input("/repo/lib.rs", "lib.rs")),
    );
    let p = selected.select_workspace(project())?.build()?;
    assert_eq!(p.workspace_spec("code")?.mounts.len(), 2);
    assert_eq!(p.sandbox_spec("checks")?.workspace, "code");
    let foreign = Named::new(
        "code",
        SOURCE,
        workspace()?.sandbox("checks", runner().workspace("other")),
    );
    assert!(foreign.select_workspace(project()).is_err());
    let missing = Named::new(
        "code",
        SOURCE,
        workspace()?.sandbox("checks", runner().stage_input("/private/key", "key")),
    );
    assert!(missing.select_workspace(project())?.build().is_err());
    Ok(())
}

#[test]
fn inline_workspace_and_identity_are_checked_without_fetching_credentials() -> Result<()> {
    use agent360_sdk::{
        AgentIdentity, Identity, Model, ProjectAgent,
        prelude::EchoProvider,
        settings::SecretString,
        workspace::{Workspace, WorkspaceMount},
    };
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    struct Tokens(Arc<AtomicUsize>);
    impl AgentIdentity for Tokens {
        fn get_token(&self, id: &str, subject: Option<&SecretString>) -> Result<SecretString> {
            assert_eq!(id, "reviewer");
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(SecretString::new(if subject.is_some() {
                "delegated-test-value"
            } else {
                "autonomous-test-value"
            }))
        }
    }
    let calls = Arc::new(AtomicUsize::new(0));
    let builder = agent360_sdk::project! {"coding",SOURCE;
        identity(Identity{callers:Some(||panic!("inspection resolved caller policy")),agents:Some(Arc::new(Tokens(calls.clone())))});
        workspace(Workspace{
            id:"code",
            filesystem:MemoryFilesystem::per_run().read_only(),
            mounts:vec!["/repo".into(),WorkspaceMount::new("/out",MemoryFilesystem::per_run())],
            tools:vec![Files::Read,Files::ProposeWrite],
            sandbox:Some(("check",Sandbox::builder(SandboxSpec::new(Provider::Custom,"private").command("lint")).stage_input("/repo/lib.rs","lib.rs"))),
            ..Default::default()
        });
    };
    let project = builder
        .model("offline", Model::new(EchoProvider, "fixture/echo"), SOURCE)
        .agent(ProjectAgent::new(
            "reviewer",
            SOURCE,
            ProjectSource::new("src/agent360_src/agents/prompts/reviewer.md", "Read."),
            "offline",
        ))
        .build()?;
    let w = project.workspace_spec("code")?;
    assert_eq!(w.mounts[0].filesystem.mode, Access::ReadOnly);
    assert_eq!(w.mounts[1].filesystem.mode, Access::Review);
    assert_eq!(project.sandbox_spec("check")?.workspace, "code");
    assert!(project.agent_token("unknown", None).is_err());
    assert!(
        project
            .agent_token("reviewer", Some(&SecretString::new(" ")))
            .is_err()
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        project.agent_token("reviewer", None)?.expose(),
        "autonomous-test-value"
    );
    assert_eq!(
        project
            .agent_token("reviewer", Some(&SecretString::new("subject")))?
            .expose(),
        "delegated-test-value"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(
        !serde_json::to_string(&project.source_index()?)
            .unwrap()
            .contains("test-value")
    );
    assert!(
        Project::builder("coding", SOURCE)
            .project_identity(Identity::default())?
            .project_identity(Identity::default())
            .is_err()
    );
    Ok(())
}

#[cfg(unix)]
#[test]
#[ignore = "requires a reviewed local Node 24 Linux image by immutable ID"]
fn typed_program_in_pinned_workspace() -> Result<()> {
    let image = std::env::var("AGENT360_TEST_NODE_IMAGE").unwrap();
    let backend = DockerTypescript::pinned(&image)?;
    let s = scope();
    let w = AgentWorkspace::builder()
        .mount("/", MemoryFilesystem::per_run())
        .tools([Files::Read])
        .build()?
        .0;
    let r = Requested::default()
        .command("typescript-v1")
        .files(w.tools.clone());
    let lease = Lease::open(
        &s,
        "code",
        &w,
        r.clone(),
        issue(&s, &w, &r),
        &Bindings::new(),
        None,
    )?;
    let mut spec = SandboxSpec::new(Provider::Docker, "typescript").command("typescript-v1");
    spec.workspace = "code".into();
    spec.timeout_ms = 10000;
    spec.max_output_bytes = 16384;
    let tmp = Temp::new();
    let receipts = PrivateReceipts::open(&tmp.0.join("jobs"))?;
    let session = lease
        .workspace(&s)?
        .with_sandbox(spec, &backend, &receipts)?;
    let mut call = Call::new("program", "typescript-v1");
    call.stdin = br#"const x: unknown = await tools.double({"value":21}); const y: number = await tools.double({"value":2}); return [y,x];"#.to_vec();
    let result = session.sandbox()?.execute_command(call, |digest| {
        Grant::issue(digest, unix_time_ms() + 15000, &["launch"])
    })?;
    let code = String::from_utf8(result.stdout).unwrap();
    assert!(!code.contains("unknown"));
    use agent360_sdk::{Agent, CodeMode, Invocation, ToolCall, ToolRegistry, named_tool};
    use serde_json::json;
    let (_, tool) = CodeMode::new("run", ["double"], 2)?.registration();
    let (_, double) = named_tool(
        "double",
        "Double",
        json!({"type":"object"}),
        |args: serde_json::Value| Ok(args["value"].as_u64().unwrap() * 2),
    );
    let agent = Agent::new("worker", "help", "fixture");
    let ctx = Invocation::default();
    let mut registry = ToolRegistry::new(&agent, &[tool.as_ref(), double.as_ref()], &ctx)?;
    let checked = registry.authorize_batch(vec![ToolCall {
        id: "outer".into(),
        name: "run".into(),
        arguments: json!({"code":code}),
    }])?;
    assert_eq!(
        ToolRegistry::invoke(checked.into_iter().next().unwrap())?.result?,
        json!([4, 42])
    );
    for bad in [
        "return process.env;",
        "return require('fs').readFileSync('/etc/passwd');",
        "return fetch('https://example.com');",
        "while(true){}",
    ] {
        assert!(tool.validate_input(&json!({"code":bad})).is_err());
    }
    Ok(())
}

#[test]
fn remote_frontend_checks_isolation_and_stops_runaway_jobs() -> Result<()> {
    use agent360_sdk::{RemoteJob, RemoteTypescript, RemoteWorker, WorkerIsolation};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    };
    struct Worker(bool, Arc<AtomicUsize>);
    struct JobGuard(String, Arc<AtomicUsize>);
    impl RemoteWorker for Worker {
        fn isolation(&self) -> Result<WorkerIsolation> {
            Ok(WorkerIsolation {
                revision: "fixture-v1".into(),
                no_network: self.0,
                no_host_files: true,
                no_credentials: true,
                hard_deadline: true,
                memory_limit_bytes: 1048576,
            })
        }
        fn start(
            &self,
            _: &str,
            rev: &str,
            source: &str,
            _: u64,
            _: usize,
        ) -> Result<Box<dyn RemoteJob>> {
            assert_eq!(rev, "fixture-v1");
            self.1.fetch_add(1, SeqCst);
            Ok(Box::new(JobGuard(source.into(), self.1.clone())))
        }
    }
    impl RemoteJob for JobGuard {
        fn poll(&mut self) -> Result<Option<Vec<u8>>> {
            Ok(match self.0.as_str() {
                "spin" => None,
                "overflow" => Some(vec![0; 16385]),
                _ => Some(self.0.replace(": number", "").into_bytes()),
            })
        }
        fn close(&mut self) -> Result<()> {
            self.1.fetch_sub(1, SeqCst);
            Ok(())
        }
    }
    struct Control(Vec<u8>, std::cell::Cell<usize>);
    impl ProcessControl for Control {
        fn check(&self) -> Result<()> {
            if self.1.get() == 0 {
                return Err(agent360_sdk::Error("cancelled".into()));
            }
            self.1.set(self.1.get() - 1);
            Ok(())
        }
        fn chunk(&mut self, _: bool, b: &[u8]) -> Result<()> {
            self.0.extend_from_slice(b);
            Ok(())
        }
    }
    let active = Arc::new(AtomicUsize::new(0));
    let bind = |safe, rev| RemoteTypescript::new(Box::new(Worker(safe, active.clone())), rev);
    assert!(bind(false, "fixture-v1").is_err());
    assert!(bind(true, "wrong").is_err());
    let backend = bind(true, "fixture-v1")?;
    let mut spec = SandboxSpec::new(Provider::Custom, "remote").command("typescript-v1");
    spec.workspace = "code".into();
    spec.timeout_ms = 20;
    spec.max_output_bytes = 16384;
    spec.isolated = true;
    for (source, ticks) in [
        ("spin", 1000),
        ("spin", 2),
        ("overflow", 1000),
        ("const a: number = 1;", 1000),
    ] {
        let mut call = Call::new("remote", "typescript-v1");
        call.stdin = source.as_bytes().to_vec();
        let mut ctrl = Control(vec![], ticks.into());
        let res = backend.execute(
            Dispatch {
                call: &call,
                spec: &spec,
                input: &Manifest::new(),
                key: "job",
                shared: None,
            },
            &mut ctrl,
        );
        if source.starts_with("const") {
            res?;
            assert_eq!(ctrl.0, b"const a = 1;")
        } else {
            assert!(res.is_err());
            assert!(ctrl.0.is_empty());
        }
        assert_eq!(active.load(SeqCst), 0);
    }
    Ok(())
}
