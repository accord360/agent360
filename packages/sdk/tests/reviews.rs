#[path = "support/connector.rs"]
mod connector;
use agent360_sdk::sources::*;
use connector::*;
use std::sync::{Arc, Mutex};

fn scope(g: &Grant) -> ReviewScope {
    ReviewScope {
        tenant: g.tenant.clone(),
        principal: g.principal.clone(),
        instance: g.instance.clone(),
        installation: g.installation.clone(),
        repository: g.repositories[0].clone(),
        project: "gtm".into(),
        root: "apps/gtm".into(),
        target: "main".into(),
    }
}
#[derive(Default)]
struct State {
    written: Option<(String, ObjectId)>,
    pr: Option<RemoteReview>,
    lost: bool,
    writes: usize,
    opens: usize,
}
#[derive(Default, Clone)]
struct Customer(Arc<Mutex<State>>);
impl ReviewExtension for Customer {
    fn support(&self) -> ReviewSupport {
        ReviewSupport {
            expected_head: true,
            reconciliation: true,
            verified_events: true,
        }
    }
    fn write(&self, ctx: &ReviewContext<'_>, patch: &ReviewPatch) -> Reply<ObjectId> {
        ctx.check()?;
        let mut st = self.0.lock().unwrap();
        let key = agent360_sdk::git::digest(&(ctx.branch, patch)).unwrap();
        if let Some((prev, h)) = &st.written
            && prev == &key
        {
            return Ok(h.clone());
        }
        if st.written.as_ref().map(|x| &x.1) != patch.expected.as_ref() {
            return Err(Failure::Stale);
        }
        st.writes += 1;
        let head = ObjectId(key[..40].into());
        st.written = Some((key, head.clone()));
        if let Some(pr) = st.pr.as_mut() {
            pr.head = head.clone()
        }
        Ok(head)
    }
    fn find(&self, ctx: &ReviewContext<'_>) -> Reply<Option<RemoteReview>> {
        ctx.check()?;
        Ok(self.0.lock().unwrap().pr.clone())
    }
    fn open(&self, ctx: &ReviewContext<'_>, head: &ObjectId) -> Reply<RemoteReview> {
        ctx.check()?;
        let mut st = self.0.lock().unwrap();
        if st.pr.is_none() {
            st.opens += 1;
            st.pr = Some(RemoteReview {
                id: "41".into(),
                head: head.clone(),
                state: ReviewState::Open,
                merged: None,
            });
            if st.lost {
                st.lost = false;
                return Err(Failure::Unavailable);
            }
        }
        Ok(st.pr.clone().unwrap())
    }
}
fn register(p: impl Provider, g: &Grant, cloud: Option<Cloud>) -> Reply<()> {
    let c = ExecutionControl::default();
    let mut r = Registry::default();
    let policy = scope(g);
    if let Some(api) = cloud {
        let ext = CloudReviews::new(
            api,
            policy.clone(),
            "offline".into(),
            unix_time_ms() + 60_000,
        )?;
        r.register(g.clone(), WithReviews(p, ext))?;
    } else {
        r.register(g.clone(), WithReviews(p, Customer::default()))?;
    }
    let a = r.access("org", "dev", "git", &c)?;
    conformance::review_access(a, &policy)?;
    assert!(r.access("another", "dev", "git", &c).is_err());
    Ok(())
}
#[test]
fn provider_contract() -> Reply<()> {
    for api in [Cloud::GitHub, Cloud::Bitbucket, Cloud::Azure] {
        let (g, p, _, _) = cloud_fixture(api, files(), "a".repeat(40));
        register(p, &g, Some(api))?;
        assert!(CloudReviews::new(api, scope(&g), "offline".into(), unix_time_ms()).is_err());
    }
    register(private(), &grant(), None)?;
    for enabled in [false, true] {
        let g = Grant {
            review: enabled,
            ..grant()
        };
        let mut registry = Registry::default();
        if enabled {
            registry.register(g.clone(), private())?;
        } else {
            registry.register(g.clone(), WithReviews(private(), Customer::default()))?;
        }
        let c = ExecutionControl::default();
        let a = registry.access("org", "dev", "git", &c)?;
        assert!(a.review_extension(&scope(&g), &c).is_err());
    }
    Ok(())
}
fn policy(g: &Grant, mode: Hosting) -> ReviewPolicy {
    ReviewPolicy {
        scope: scope(g),
        hosting: mode,
        owners: ["application/gtm-agents-demo".into()].into(),
        checks: vec![],
    }
}
#[test]
fn isolated_host_bindings() -> Reply<()> {
    let state = std::env::temp_dir().join(nonce()?);
    let c = ExecutionControl::default();
    for (tenant, mode) in [("one", Hosting::Managed), ("two", Hosting::SelfHosted)] {
        let g = Grant {
            tenant: tenant.into(),
            ..grant()
        };
        let mut host = SourceHost::new(g.tenant.clone(), g.principal.clone(), &state, None)?;
        host.register(
            g.clone(),
            allowed(&g),
            WithReviews(
                PrivateGit {
                    files: files(),
                    ..private()
                },
                Customer::default(),
            ),
        )?;
        let mut foreign = policy(&g, mode);
        foreign.scope.tenant = "different".into();
        assert!(host.enable_reviews(foreign).is_err());
        host.enable_reviews(policy(&g, mode))?;
        assert!(
            host.execute("same", Request::Status, &c)?
                .get("view")
                .is_none()
        );
        let data = host.execute(
            "same",
            Request::Open {
                project: "gtm".into(),
                target: Target {
                    instance: "git".into(),
                    locator: "org/mono".into(),
                    branch: "main".into(),
                    commit: ObjectId("a".repeat(40)),
                },
            },
            &c,
        )?;
        assert_eq!(data["view"]["binding"]["identity"]["tenant"], tenant);
    }
    std::fs::remove_file(state).unwrap();
    Ok(())
}
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};
type Files = BTreeMap<String, Vec<u8>>;
const PROMPT: &str = "src/agent360_src/agents/prompts/gtm.md";
const INDEX: &str = "apps/gtm/studio.bindings.json";
fn data() -> Files {
    let mut files = files();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/examples/gtm-agents");
    let bytes = std::fs::read(root.join("studio.bindings.json")).unwrap();
    let index: agent360_sdk::ProjectSources = serde_json::from_slice(&bytes).unwrap();
    files.insert(INDEX.into(), bytes);
    for f in index.components.values().flatten() {
        files.insert(
            format!("apps/gtm/{f}"),
            std::fs::read(root.join(f)).unwrap(),
        );
    }
    files
}
fn prepared(g: &Grant, mode: Hosting, f: &Files) -> ReviewPolicy {
    let mut p = policy(g, mode);
    let index: agent360_sdk::ProjectSources = serde_json::from_slice(&f[INDEX]).unwrap();
    p.owners = index.components.keys().cloned().collect();
    p
}
fn open(h: &SourceHost, g: &Grant, pin: &str) -> Reply<String> {
    let r = h.execute(
        "session",
        Request::Open {
            project: "gtm".into(),
            target: Target {
                instance: g.instance.clone(),
                locator: g.repositories[0].locator.clone(),
                branch: "main".into(),
                commit: ObjectId(pin.into()),
            },
        },
        &ExecutionControl::default(),
    )?;
    assert_eq!(r["review_enabled"], true);
    Ok(r["ticket"].as_str().unwrap().into())
}
fn request(h: &SourceHost, t: &str, op: Value) -> Reply<Value> {
    let res = h.execute(
        "session",
        Request::Review {
            ticket: t.into(),
            operation: serde_json::from_value(op).unwrap(),
        },
        &ExecutionControl::default(),
    )?;
    Ok(res["review"].clone())
}
fn host(state: &Path, client: &Customer, p: ReviewPolicy, git: PrivateGit) -> Reply<SourceHost> {
    let g = grant();
    let mut h = SourceHost::new(g.tenant.clone(), g.principal.clone(), state, None)?;
    h.register(
        g.clone(),
        attest(&g, "private", &git.commit, &git.files),
        WithReviews(git, client.clone()),
    )?;
    h.enable_reviews(p)?;
    Ok(h)
}
fn preview(text: &str) -> Value {
    json!({"kind":"preview","path":PROMPT,"after":text})
}
fn confirm(h: &SourceHost, t: &str, mut op: Value) -> Reply<Value> {
    let plan = request(h, t, op.clone())?;
    op["kind"] = json!("submit");
    op["confirmation"] = plan["confirmation"].clone();
    Ok(op)
}
#[test]
fn confirmed_retry_after_restart_and_update() -> Reply<()> {
    for mode in [Hosting::Managed, Hosting::SelfHosted] {
        let state = std::env::temp_dir().join(nonce()?);
        let remote = Customer::default();
        remote.0.lock().unwrap().lost = true;
        let f = data();
        let p = prepared(&grant(), mode, &f);
        let git = || PrivateGit {
            files: f.clone(),
            ..private()
        };
        let h = host(&state, &remote, p.clone(), git())?;
        let t = open(&h, &grant(), &git().commit)?;
        let cmd = confirm(&h, &t, preview("new prompt"))?;
        let mut tamper = cmd.clone();
        tamper["after"] = json!("substituted");
        assert_eq!(request(&h, &t, tamper), Err(Failure::Stale));
        assert_eq!(remote.0.lock().unwrap().writes, 0);
        assert_eq!(request(&h, &t, cmd.clone()), Err(Failure::Unavailable));
        drop(h);
        let live = git();
        let revoked = live.revoked.clone();
        let h = host(&state, &remote, p.clone(), live)?;
        let receipt = request(&h, &t, cmd.clone())?;
        assert_eq!(receipt["remote"]["id"], "41");
        assert_eq!(request(&h, &t, cmd.clone())?, receipt);
        let mut update = preview("second");
        update["previous"] = receipt["id"].clone();
        let second = request(&h, &t, confirm(&h, &t, update)?)?;
        assert_eq!(second["branch"], receipt["branch"]);
        assert_ne!(second["remote"]["head"], receipt["remote"]["head"]);
        assert_eq!(request(&h, &t, cmd.clone()), Err(Failure::Stale));
        revoked.store(true, std::sync::atomic::Ordering::Release);
        assert_eq!(request(&h, &t, cmd.clone()), Err(Failure::Denied));
        let changed = host(
            &state,
            &remote,
            p.clone(),
            PrivateGit {
                commit: "b".repeat(40),
                ..git()
            },
        )?;
        assert!(request(&changed, &t, cmd.clone()).is_err());
        let mut denied = p;
        denied.owners.remove("prompt/gtm");
        let changed = host(&state, &remote, denied, git())?;
        assert_eq!(request(&changed, &t, cmd), Err(Failure::Denied));
        let st = remote.0.lock().unwrap();
        assert_eq!((st.writes, st.opens), (2, 1));
        std::fs::remove_file(state).unwrap();
    }
    Ok(())
}
#[test]
fn authenticated_events_are_hints_only() -> Reply<()> {
    use hmac::{Hmac, KeyInit, Mac};
    let state = std::env::temp_dir().join(nonce()?);
    let remote = Customer::default();
    let f = data();
    let git = PrivateGit {
        files: f.clone(),
        ..private()
    };
    let revoked = git.revoked.clone();
    let p = prepared(&grant(), Hosting::Managed, &f);
    let id = attest(&grant(), "private", &git.commit, &f)[0]
        .evidence
        .clone()
        .unwrap()
        .identity;
    let h = host(&state, &remote, p, git)?;
    let t = open(&h, &grant(), &"a".repeat(40))?;
    let receipt = request(&h, &t, confirm(&h, &t, preview("signed event test"))?)?;
    let mut event = ReviewEvent {
        identity: id.clone(),
        branch: receipt["branch"].as_str().unwrap().into(),
        delivery: "one".into(),
        timestamp_ms: unix_time_ms(),
        hosting: Hosting::Managed,
    };
    let key = [7; 32];
    let c = ExecutionControl::default();
    let send = |e: &ReviewEvent| {
        let body = serde_json::to_vec(e).unwrap();
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&key).unwrap();
        mac.update(&body);
        h.review_event(&key, &body, &mac.finalize().into_bytes(), &c)
    };
    assert_eq!(
        h.review_event(&key, &serde_json::to_vec(&event).unwrap(), &[0; 32], &c),
        Err(Failure::Denied)
    );
    event.identity.tenant = "foreign".into();
    assert_eq!(send(&event), Err(Failure::Denied));
    event.identity = id;
    assert_eq!(send(&event)?["remote"]["state"], "open");
    assert_eq!(send(&event)?["duplicate"], true);
    event.delivery = "later".into();
    let head = remote.0.lock().unwrap().pr.as_ref().unwrap().head.clone();
    remote.0.lock().unwrap().pr.as_mut().unwrap().head = ObjectId("e".repeat(40));
    assert_eq!(send(&event), Err(Failure::Stale));
    {
        let mut st = remote.0.lock().unwrap();
        let pr = st.pr.as_mut().unwrap();
        pr.head = head;
        pr.state = ReviewState::Merged;
        pr.merged = Some(ObjectId("d".repeat(40)));
    }
    assert_eq!(send(&event)?["remote"]["merged"], "d".repeat(40));
    event.delivery = "early".into();
    event.timestamp_ms -= 5000;
    assert_eq!(send(&event)?["remote"]["state"], "merged");
    event.timestamp_ms -= 300_000;
    assert_eq!(send(&event), Err(Failure::Denied));
    event.timestamp_ms = unix_time_ms();
    revoked.store(true, std::sync::atomic::Ordering::Release);
    assert_eq!(send(&event), Err(Failure::Denied));
    let st = remote.0.lock().unwrap();
    assert_eq!((st.writes, st.opens), (1, 1));
    std::fs::remove_file(state).unwrap();
    Ok(())
}
#[test]
fn refresh_tracks_independent_developer_commit_after_merge() -> Reply<()> {
    for mode in [Hosting::SelfHosted, Hosting::Managed] {
        let state = std::env::temp_dir().join(nonce()?);
        let client = Customer::default();
        let g = grant();
        let deployed = ObjectId("a".repeat(40));
        let create = |pin: &str, text: &str| -> Reply<SourceHost> {
            let mut f = data();
            f.insert(format!("apps/gtm/{PROMPT}"), text.as_bytes().to_vec());
            let p = prepared(&g, mode, &f);
            let project = attest(&g, "private", pin, &f);
            let runtime = Runtime {
                identity: project[0].evidence.as_ref().unwrap().identity.clone(),
                commit: deployed.clone(),
            };
            let mut h =
                SourceHost::new(g.tenant.clone(), g.principal.clone(), &state, Some(runtime))?;
            h.register(
                g.clone(),
                project,
                WithReviews(
                    PrivateGit {
                        files: f,
                        commit: pin.into(),
                        ..private()
                    },
                    client.clone(),
                ),
            )?;
            h.enable_reviews(p)?;
            Ok(h)
        };
        let h = create(&deployed.0, "initial")?;
        let t = open(&h, &g, &deployed.0)?;
        let receipt = request(&h, &t, confirm(&h, &t, preview("proposed"))?)?;
        let merged = ObjectId("b".repeat(40));
        {
            let mut s = client.0.lock().unwrap();
            let review = s.pr.as_mut().unwrap();
            review.state = ReviewState::Merged;
            review.merged = Some(merged.clone());
        }
        for (rev, expected) in [(&merged.0, "proposed"), (&"c".repeat(40), "independent")] {
            let fresh = create(rev, expected)?;
            let result =
                fresh.execute("session", Request::Refresh, &ExecutionControl::default())?;
            assert_eq!(result["view"]["binding"]["revision"]["commit"], *rev);
            assert_eq!(result["view"]["deployed"], deployed.0);
            let ticket = result["ticket"].as_str().unwrap();
            let inspect = request(&fresh, ticket, json!({"kind":"inspect","id":receipt["id"]}))?;
            assert_eq!(inspect["remote"]["merged"], merged.0);
            assert_eq!(inspect["remote"]["head"], receipt["remote"]["head"]);
            let source = request(&fresh, ticket, json!({"kind":"read","path":PROMPT}))?;
            assert_eq!(source["plan"]["files"][0]["before"], expected);
        }
        std::fs::remove_file(state).unwrap();
    }
    Ok(())
}
struct Repo {
    dir: std::path::PathBuf,
    pin: String,
    files: Files,
}
impl Repo {
    fn create() -> Self {
        Self::with_files(data())
    }
    fn with_files(files: Files) -> Self {
        let dir = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(nonce().unwrap());
        let pin = commit_fixture(&dir.join("repo"), &files);
        Self { dir, pin, files }
    }
    fn visit(
        &self,
        mut run: impl FnMut(&SourceHost, &Grant, Hosting, &Customer) -> Reply<()>,
        settings: impl Fn(&mut ReviewPolicy),
    ) -> Reply<()> {
        for (n, (kind, mode)) in [
            ("local", Hosting::Local),
            ("private", Hosting::SelfHosted),
            ("private", Hosting::Managed),
            ("github", Hosting::Managed),
            ("bitbucket", Hosting::SelfHosted),
            ("azure", Hosting::Managed),
        ]
        .into_iter()
        .enumerate()
        {
            let mut g = grant();
            let remote = Customer::default();
            let mut h = SourceHost::new(
                g.tenant.clone(),
                g.principal.clone(),
                &self.dir.join("shared.sqlite"),
                None,
            )?;
            match kind {
                "local" => {
                    let provider = Local::open(&self.dir.join("repo"))?;
                    g.repositories[0].id = provider.identity().into();
                    h.register(
                        g.clone(),
                        attest(&g, kind, &self.pin, &self.files),
                        provider,
                    )?;
                }
                "private" => {
                    let provider = PrivateGit {
                        files: self.files.clone(),
                        commit: self.pin.clone(),
                        ..private()
                    };
                    h.register(
                        g.clone(),
                        attest(&g, kind, &self.pin, &self.files),
                        WithReviews(provider, remote.clone()),
                    )?;
                }
                _ => {
                    let api = match kind {
                        "github" => Cloud::GitHub,
                        "bitbucket" => Cloud::Bitbucket,
                        _ => Cloud::Azure,
                    };
                    let (cloud, provider, _, _) =
                        cloud_fixture(api, self.files.clone(), self.pin.clone());
                    g = cloud;
                    g.instance = format!("cloud{n}");
                    h.register(
                        g.clone(),
                        attest(&g, kind, &self.pin, &self.files),
                        WithReviews(provider, remote.clone()),
                    )?;
                }
            }
            let mut p = prepared(&g, mode, &self.files);
            settings(&mut p);
            h.enable_reviews(p)?;
            run(&h, &g, mode, &remote)?;
        }
        Ok(())
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
#[test]
fn same_source_isolated_review_state() -> Reply<()> {
    let repo = Repo::create();
    let mut baseline = None;
    let mut branches = std::collections::BTreeSet::new();
    let c = ExecutionControl::default();
    repo.visit(
        |h, g, mode, _| {
            let t = open(h, g, &repo.pin)?;
            let view = h.recheck("session", &t, &c)?;
            let inventory = json!([
                view.binding.identity.project,
                view.components,
                view.files,
                view.verified
            ]);
            assert_eq!(baseline.get_or_insert(inventory.clone()), &inventory);
            assert_eq!(
                request(h, &t, json!({"kind":"history"}))?["history"],
                json!([])
            );
            if mode != Hosting::Local {
                let r = request(h, &t, confirm(h, &t, preview("change"))?)?;
                assert!(branches.insert(r["branch"].clone().to_string()));
            }
            Ok(())
        },
        |_| {},
    )?;
    let shared = repo.dir.join("shared.sqlite");
    for (tenant, instance) in [("first", "one"), ("second", "two"), ("first", "three")] {
        let g = Grant {
            tenant: tenant.into(),
            instance: instance.into(),
            ..grant()
        };
        let mut h = SourceHost::new(g.tenant.clone(), g.principal.clone(), &shared, None)?;
        let provider = PrivateGit {
            files: repo.files.clone(),
            commit: repo.pin.clone(),
            ..private()
        };
        h.register(
            g.clone(),
            attest(&g, "private", &repo.pin, &repo.files),
            WithReviews(provider, Customer::default()),
        )?;
        h.enable_reviews(prepared(&g, Hosting::Managed, &repo.files))?;
        let ticket = open(&h, &g, &repo.pin)?;
        assert_eq!(
            request(&h, &ticket, json!({"kind":"history"}))?["history"],
            json!([])
        );
        let r = request(&h, &ticket, confirm(&h, &ticket, preview("change"))?)?;
        assert!(branches.insert(r["branch"].clone().to_string()));
    }
    Ok(())
}
const STEP: &str = "src/agent360_src/steps/internal_draft.rs";
const FLOW: &str = "src/agent360_src/workflows/gtm_flow.rs";
const ENTRY: &str = "src/agent360_src/project.rs";
const DEMO: &str = r#"step/["demo-follow-up","internal-draft"]"#;
const INTAKE: &str = r#"step/["lead-intake","internal-draft"]"#;
impl Repo {
    fn change(&self, path: &str, before: &str, after: &str) -> Value {
        let source = String::from_utf8(self.files[&format!("apps/gtm/{path}")].clone()).unwrap();
        assert!(source.contains(before));
        json!({"kind":"preview","path":path,"after":source.replace(before,after)})
    }
    fn checked(&self, op: &Value, index: Value, owner: &str) -> CheckedEdit {
        use sha2::{Digest, Sha256};
        let sum = Sha256::digest(op["after"].as_str().unwrap().as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        CheckedEdit {
            base: ObjectId(self.pin.clone()),
            path: op["path"].as_str().unwrap().into(),
            after_digest: sum,
            index: serde_json::to_string_pretty(&index).unwrap() + "\n",
            affected: [owner.into()].into(),
        }
    }
}
#[test]
fn definition_placements_topology_and_registration_parity() -> Reply<()> {
    let repo = Repo::create();
    let step = repo.change(STEP, "Internal draft ·", "Verified internal draft ·");
    let approval = repo.change(
        FLOW,
        "b.review_required(),",
        "b.review_required() || cfg!(debug_assertions),",
    );
    let registration = repo.change(
        ENTRY,
        "daily_capacity => capacity_plan",
        "daily_capacity => gtm_flow",
    );
    let mut baseline = None;
    repo.visit(
        |h, g, _, remote| {
            let t = open(h, g, &repo.pin)?;
            let shared = request(h, &t, step.clone())?;
            let single = request(h, &t, approval.clone())?;
            let plans = json!([shared["plan"], single["plan"]]);
            assert_eq!(baseline.get_or_insert(plans.clone()), &plans);
            let owners = plans[0]["owners"].as_array().unwrap();
            for name in [DEMO, INTAKE, "step-definition/internal-draft"] {
                assert!(owners.contains(&json!(name)))
            }
            assert_eq!(plans[0]["files"].as_array().unwrap().len(), 1);
            assert_eq!(plans[1]["files"].as_array().unwrap().len(), 1);
            assert_eq!(plans[1]["files"][0]["path"], FLOW);
            assert!(!plans[1].to_string().contains("hr-flow"));
            // The inline route writer is restricted to a compiled destination span.
            // Even with all owners, a whole-file registration review must not bypass it.
            assert_eq!(
                request(h, &t, registration.clone()),
                Err(Failure::Unsupported)
            );
            assert!(request(h, &t, preview("password = do-not-store")).is_err());
            assert!(request(h, &t, json!({"kind":"read","path":"../outside.rs"})).is_err());
            assert_eq!(remote.0.lock().unwrap().writes, 0);
            Ok(())
        },
        |_| {},
    )?;
    repo.visit(
        |h, g, _, remote| {
            let t = open(h, g, &repo.pin)?;
            assert_eq!(request(h, &t, step.clone()), Err(Failure::Denied));
            assert_eq!(remote.0.lock().unwrap().writes, 0);
            Ok(())
        },
        |p| {
            p.owners.remove(DEMO);
        },
    )
}

#[test]
fn checked_registration_in_an_editable_project_includes_generated_owners() -> Reply<()> {
    // Keep the multi-file registration contract on a project without protected route spans.
    let mut sources = files();
    let mut index: Value = serde_json::from_slice(&sources[INDEX]).unwrap();
    index["writers"] = json!({"application/gtm-agents-demo":"rust"});
    sources.insert(INDEX.into(), serde_json::to_vec_pretty(&index).unwrap());
    sources.insert(
        format!("apps/gtm/{ENTRY}"),
        br#"agent360_sdk::project! { "gtm-agents-demo"; }"#.to_vec(),
    );
    let repo = Repo::with_files(sources);
    let registration = repo.change(ENTRY, "; }", "; step(builtins::NOTIFY); }");
    let added = "step-definition/sdk.notify";
    index["components"][added] = json!([ENTRY]);
    index["resources"] = json!({(added):{"version":1,"schema":{"type":"object"},"references":[],"writer":"rust","read_only":null}});
    let receipt = repo.checked(&registration, index, added);
    let mut baseline = None;
    repo.visit(
        |h, g, mode, remote| {
            let t = open(h, g, &repo.pin)?;
            let review = request(h, &t, registration.clone())?;
            let plan = &review["plan"];
            assert_eq!(baseline.get_or_insert(plan.clone()), plan);
            assert_eq!(plan["files"].as_array().unwrap().len(), 2);
            assert_eq!(plan["files"][1]["path"], "studio.bindings.json");
            assert!(plan["affected"].as_array().unwrap().contains(&json!(added)));
            assert!(
                request(
                    h,
                    &t,
                    json!({"kind":"preview","path":"studio.bindings.json","after":"{}"})
                )
                .is_err()
            );
            assert_eq!(remote.0.lock().unwrap().writes, 0);
            if mode != Hosting::Local {
                request(h, &t, confirm(h, &t, registration.clone())?)?;
                assert_eq!(remote.0.lock().unwrap().writes, 1);
            }
            Ok(())
        },
        |p| {
            p.checks.push(receipt.clone());
            p.owners.insert(added.into());
        },
    )?;
    repo.visit(
        |h, g, _, remote| {
            let t = open(h, g, &repo.pin)?;
            assert_eq!(request(h, &t, registration.clone()), Err(Failure::Denied));
            assert_eq!(remote.0.lock().unwrap().writes, 0);
            Ok(())
        },
        |p| p.checks.push(receipt.clone()),
    )
}
#[test]
fn report_schema_and_sandbox_checks_are_source_only() -> Reply<()> {
    let repo = Repo::create();
    let op = repo.change(
        "src/agent360_src/tables/lead_qualifications.rs",
        "pub lead_id: String,",
        "pub lead_id: String,\n    pub lead_revision: u32,",
    );
    let limit = repo.change(
        "src/agent360_src/workspaces/lead_reports.rs",
        "Duration::from_secs(1)",
        "Duration::from_millis(900)",
    );
    let workspace = repo.change(
        "src/agent360_src/workspaces/lead_reports.rs",
        "INPUT_BYTES: usize = 512",
        "INPUT_BYTES: usize = 480",
    );
    let index: Value = serde_json::from_slice(&repo.files[INDEX]).unwrap();
    let mut table = index.clone();
    let schema = &mut table["resources"]["table/lead_qualifications"]["schema"];
    schema["properties"]["lead_revision"] = json!({"type":"integer","minimum":0});
    schema["required"]
        .as_array_mut()
        .unwrap()
        .push(json!("lead_revision"));
    let mut sandbox = index.clone();
    let props = &mut sandbox["resources"]["sandbox/report-builder"]["schema"]["properties"];
    let mut spec: agent360_sdk::mounted::SandboxSpec =
        serde_json::from_value(props["sandbox"]["const"].clone()).unwrap();
    spec.timeout_ms = 900;
    props["timeout_ms"]["const"] = json!(900);
    props["revision"]["const"] = json!(spec.revision().unwrap());
    props["sandbox"]["const"] = json!(spec);
    let mut ws = index;
    let props = &mut ws["resources"]["workspace/lead-reports"]["schema"]["properties"];
    let mut spec: agent360_sdk::mounted::WorkspaceSpec =
        serde_json::from_value(props["workspace"]["const"].clone()).unwrap();
    spec.report.as_mut().unwrap().input = 480;
    spec.mounts[0].filesystem.max_bytes = 480 + 1024;
    props["max_input_bytes"]["const"] = json!(480);
    props["revision"]["const"] = json!(spec.revision().unwrap());
    props["workspace"]["const"] = json!(spec);
    let report = "registration/lead-qualification-report";
    let checks = vec![
        repo.checked(&op, table, report),
        repo.checked(&limit, sandbox, report),
        repo.checked(&workspace, ws, report),
    ];
    let mut baseline = None;
    repo.visit(
        |h, g, _, remote| {
            let ticket = open(h, g, &repo.pin)?;
            let mut plans = vec![];
            for (cmd, note) in [
                (&op, "migration"),
                (&limit, "security"),
                (&workspace, "adapter"),
            ] {
                let result = request(h, &ticket, cmd.clone())
                    .unwrap_or_else(|error| panic!("{} {note} preview: {error:?}", g.instance));
                let plan = &result["plan"];
                assert!(
                    plan["affected"]
                        .as_array()
                        .unwrap()
                        .contains(&json!(report))
                );
                assert!(plan["impacts"].to_string().contains(note));
                assert_eq!(plan["files"][1]["path"], "studio.bindings.json");
                plans.push(plan.clone());
            }
            assert_eq!(baseline.get_or_insert(plans.clone()), &plans);
            let changed = repo.change(
                "src/agent360_src/workspaces/lead_reports.rs",
                "Provider::Docker",
                "Provider::Local",
            );
            assert_eq!(request(h, &ticket, changed), Err(Failure::Unsupported));
            let st = remote.0.lock().unwrap();
            assert_eq!((st.writes, st.opens), (0, 0));
            Ok(())
        },
        |p| p.checks = checks.clone(),
    )?;
    repo.visit(
        |h, g, _, remote| {
            let t = open(h, g, &repo.pin)?;
            for cmd in [&op, &limit, &workspace] {
                assert_eq!(request(h, &t, cmd.clone()), Err(Failure::Denied));
            }
            assert_eq!(remote.0.lock().unwrap().writes, 0);
            Ok(())
        },
        |p| {
            p.checks = checks.clone();
            p.owners.remove(report);
        },
    )?;
    for (path, bytes) in &repo.files {
        assert_eq!(
            std::fs::read(repo.dir.join("repo").join(path)).unwrap(),
            *bytes
        );
    }
    assert!(std::fs::read_dir(&repo.dir).unwrap().all(|e| matches!(
        e.unwrap().file_name().to_str(),
        Some("repo" | "shared.sqlite")
    )));
    Ok(())
}
#[test]
fn settings_use_declared_schema_and_mapped_path() -> Reply<()> {
    let repo = Repo::create();
    let path = "src/agent360_src/settings/agent-defaults.json";
    let valid = repo.change(path, "\"gtm\": 8", "\"gtm\": 6");
    let invalid = repo.change(path, "\"gtm\": 8", "\"gtm\": 42");
    repo.visit(
        |h, g, _, remote| {
            let t = open(h, g, &repo.pin)?;
            let r = request(h, &t, valid.clone())?;
            assert_eq!(r["plan"]["files"][0]["path"], path);
            assert_eq!(request(h, &t, invalid.clone()), Err(Failure::Invalid));
            assert_eq!(remote.0.lock().unwrap().writes, 0);
            Ok(())
        },
        |_| {},
    )
}

/// The same edits drive the clean-checkout build and activation rehearsal.
#[test]
fn reviewed_gtm_diff_matrix() -> Reply<()> {
    let mut files = data();
    let settings = "apps/gtm/src/agent360_src/settings/agent-defaults.json";
    let old = String::from_utf8(files[settings].clone()).unwrap();
    files.insert(
        settings.into(),
        old.replace("\"gtm\": 8", "\"gtm\": 4").into_bytes(),
    );
    let dir = std::env::temp_dir().canonicalize().unwrap().join(nonce()?);
    let pin = commit_fixture(&dir.join("repo"), &files);
    let repo = Repo { dir, pin, files };
    let edits: Vec<(String, Option<String>, String)> =
        serde_json::from_str(include_str!("support/publication.json")).unwrap();
    let mut baseline = None;
    repo.visit(
        |host, grant, mode, remote| {
            let ticket = open(host, grant, &repo.pin)?;
            let mut plans = vec![];
            for (name, old, new) in &edits {
                let path = format!("src/agent360_src/{name}");
                let text =
                    String::from_utf8(repo.files[&format!("apps/gtm/{path}")].clone()).unwrap();
                let next = match old {
                    Some(before) => text.replace(before, new),
                    None => format!("{text}{new}"),
                };
                let op = json!({"kind":"preview","path":path,"after":next});
                let plan = request(host, &ticket, op.clone())?["plan"].clone();
                assert_eq!(plan["files"].as_array().unwrap().len(), 1);
                assert_eq!(plan["files"][0]["path"], path);
                assert_eq!(plan["files"][0]["after"], next);
                plans.push(plan);
                if mode != Hosting::Local {
                    // Each edit targets a separate branch. The offline client
                    // models one branch at a time.
                    {
                        let mut state = remote.0.lock().unwrap();
                        state.written = None;
                        state.pr = None;
                    }
                    request(host, &ticket, confirm(host, &ticket, op)?)?;
                }
            }
            assert_eq!(baseline.get_or_insert(plans.clone()), &plans);
            assert_eq!(
                remote.0.lock().unwrap().writes,
                if mode == Hosting::Local { 0 } else { 4 }
            );
            Ok(())
        },
        |_| {},
    )
}

#[test]
fn new_sdk_modules_require_opt_in_and_review_the_whole_plan() -> Reply<()> {
    let state = std::env::temp_dir().join(nonce()?);
    let remote = Customer::default();
    let f = data();
    let git = || PrivateGit {
        files: f.clone(),
        ..private()
    };
    let mut policy = prepared(&grant(), Hosting::SelfHosted, &f);
    let mut cmd = json!({"kind":"create","modules":{
      "src/agent360_src/agents/advisor.rs":"// Proposed Rust",
      "src/agent360_src/agents/prompts/advisor.md":"Help the customer."
    },"imports":["use super::agents::advisor::advisor;"],"declarations":["agent(advisor);"]});
    let h = host(&state, &remote, policy.clone(), git())?;
    let t = open(&h, &grant(), &git().commit)?;
    assert_eq!(request(&h, &t, cmd.clone()), Err(Failure::Denied));
    drop(h);
    policy.owners.insert("studio/create".into());
    let h = host(&state, &remote, policy, git())?;
    let t = open(&h, &grant(), &git().commit)?;
    let mut invalid = cmd.clone();
    invalid["modules"][ENTRY] = json!("replace");
    assert!(request(&h, &t, invalid).is_err());
    let mut invalid = cmd.clone();
    invalid["declarations"][0] = json!("agent(advisor); unsafe {}");
    assert!(request(&h, &t, invalid).is_err());
    let preview = request(&h, &t, cmd.clone())?;
    assert_eq!(preview["plan"]["files"].as_array().unwrap().len(), 3);
    assert!(
        preview["plan"]["files"][0]["after"]
            .as_str()
            .unwrap()
            .contains("agent(advisor);")
    );
    cmd["confirmation"] = preview["confirmation"].clone();
    let mut changed = cmd.clone();
    changed["modules"]["src/agent360_src/agents/prompts/advisor.md"] = json!("Changed");
    assert_eq!(request(&h, &t, changed), Err(Failure::Stale));
    assert_eq!(remote.0.lock().unwrap().writes, 0);
    let receipt = request(&h, &t, cmd.clone())?;
    assert_eq!(receipt["remote"]["id"], "41");
    assert_eq!(request(&h, &t, cmd)?, receipt);
    assert_eq!(remote.0.lock().unwrap().writes, 1);
    std::fs::remove_file(state).unwrap();
    Ok(())
}
