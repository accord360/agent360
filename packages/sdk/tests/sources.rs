#[path = "support/connector.rs"]
mod connector;
use agent360_sdk::sources::*;
use connector::*;
use serde_json::json;
use std::sync::atomic::Ordering;
#[test]
fn registration_permissions_and_revocation() -> Reply<()> {
    let mut registry = Registry::default();
    let g = grant();
    let c = ExecutionControl::default();
    assert_eq!(
        registry.register(
            g.clone(),
            PrivateGit {
                version: 2,
                ..private()
            }
        ),
        Err(Failure::Unsupported)
    );
    let p = private();
    let denied = p.revoked.clone();
    registry.register(g.clone(), p)?;
    assert!(registry.register(g.clone(), private()).is_err());
    let a = registry.access("org", "dev", "git", &c)?;
    assert!(registry.list("other", "dev", &c).is_empty());
    assert!(a.info().review.is_none() && !a.info().local_apply);
    conformance::exercise(a, &g.repositories[0], "main", "project.rs", b"example")?;
    let tree = a.tree(&g.repositories[0], &ObjectId("a".repeat(40)), &c)?;
    denied.store(true, std::sync::atomic::Ordering::Release);
    assert_eq!(tree.read("project.rs", &c), Err(Failure::Denied));
    assert!(registry.list("org", "dev", &c).is_empty());
    for review in [true, false] {
        let mut registry = Registry::default();
        registry.register(
            Grant { review, ..grant() },
            PrivateGit {
                extension: true,
                ..private()
            },
        )?;
        let caps = registry.list("org", "dev", &c);
        assert_eq!(caps[0].review.is_some_and(|r| r.expected_head), review);
    }
    for bad in ["", "HEAD", &"f".repeat(39), &"0".repeat(40)] {
        assert!(ObjectId(bad.into()).format().is_err())
    }
    Ok(())
}
fn checkout() -> std::path::PathBuf {
    let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
        "agent360-connect-{}-{}",
        std::process::id(),
        nonce().unwrap()
    ));
    std::fs::create_dir(&path).unwrap();
    path
}
#[test]
fn local_read_only_detached_and_unborn() -> Reply<()> {
    use std::fs;
    let path = checkout();
    let c = ExecutionControl::default();
    assert!(matches!(Local::open(&path), Err(Failure::NotGit)));
    assert!(!path.join(".git").exists());
    git(&path, &["init", "-b", "main"]);
    let provider = Local::open(&path)?;
    let mut g = grant();
    g.repositories[0].id = provider.identity().into();
    let r = g.repositories[0].clone();
    let mut h = Registry::default();
    assert!(h.access("org", "dev", "git", &c).is_err());
    h.register(g, provider)?;
    let a = h.access("org", "dev", "git", &c)?;
    assert_eq!(a.refs(&r, &c), Err(Failure::MissingCommit));
    fs::write(path.join("project.rs"), "example").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/hosts", path.join("link.rs")).unwrap();
    git(&path, &["add", "."]);
    git(&path, &["commit", "-m", "fixture"]);
    fs::write(path.join("project.rs"), "private edit").unwrap();
    conformance::exercise(a, &r, "main", "project.rs", b"example")?;
    let rev = a.resolve(&r, "main", &c)?;
    assert!(a.tree(&r, &rev.commit, &c)?.get("link.rs").is_none());
    assert!(a.tree(&r, &ObjectId("f".repeat(40)), &c).is_err());
    git(&path, &["switch", "--detach"]);
    assert!(a.refs(&r, &c)?[0].detached);
    assert_eq!(
        fs::read_to_string(path.join("project.rs")).unwrap(),
        "private edit"
    );
    fs::remove_dir_all(path).unwrap();
    Ok(())
}
fn cloud_test(api: Cloud) -> Reply<()> {
    let (g, p, deny, moved) = cloud_fixture(api, files(), "a".repeat(40));
    let c = ExecutionControl::default();
    let r = g.repositories[0].clone();
    let mut registry = Registry::default();
    registry.register(g, p)?;
    let a = registry.access("org", "dev", "git", &c)?;
    conformance::exercise(
        a,
        &r,
        "main",
        "apps/gtm/src/agent360_src/project.rs",
        b"example",
    )?;
    let old = a.resolve(&r, "main", &c)?;
    let t = a.tree(&r, &old.commit, &c)?;
    moved.store(true, Ordering::Release);
    assert_ne!(a.resolve(&r, "main", &c)?, old);
    assert!(a.lookup("engineering/other/mono", &c).is_err());
    assert_eq!(
        t.read("apps/gtm/src/agent360_src/project.rs", &c)?,
        b"example"
    );
    deny.store(true, Ordering::Release);
    assert_eq!(a.refs(&r, &c), Err(Failure::Denied));
    Ok(())
}
#[test]
fn github_installation() -> Reply<()> {
    cloud_test(Cloud::GitHub)
}
#[test]
fn bitbucket_workspace() -> Reply<()> {
    cloud_test(Cloud::Bitbucket)
}
#[test]
fn azure_organization_project() -> Reply<()> {
    cloud_test(Cloud::Azure)
}
fn target() -> Target {
    Target {
        instance: "git".into(),
        locator: "org/mono".into(),
        branch: "main".into(),
        commit: ObjectId("a".repeat(40)),
    }
}
fn open(id: &str) -> Request {
    Request::Open {
        target: target(),
        project: id.into(),
    }
}
fn service(
    state: &std::path::Path,
    p: PrivateGit,
    grants: Vec<Allow>,
    runtime: Option<Runtime>,
) -> Reply<SourceHost> {
    let mut h = SourceHost::new("org".into(), "dev".into(), state, runtime)?;
    h.register(grant(), grants, p)?;
    Ok(h)
}
#[test]
fn durable_revalidation_switch_and_disconnect() -> Reply<()> {
    let dir = checkout();
    let state = dir.join("state");
    let c = ExecutionControl::default();
    let host = |commit: &str| {
        service(
            &state,
            PrivateGit {
                files: files(),
                commit: commit.into(),
                ..private()
            },
            allowed(&grant()),
            None,
        )
    };
    let h = host(&"a".repeat(40))?;
    let opened = h.execute("one", open("gtm"), &c)?;
    let first = opened["ticket"].as_str().unwrap();
    let identity: Identity =
        serde_json::from_value(opened["view"]["binding"]["identity"].clone()).unwrap();
    assert!(h.recheck("two", first, &c).is_err());
    let foreign = SourceHost::new("other".into(), "dev".into(), &state, None)?;
    assert!(foreign.recheck("one", first, &c).is_err());
    drop(h);
    let h = host(&"a".repeat(40))?;
    assert_eq!(h.execute("one", Request::Status, &c)?["ticket"], first);
    let mut stale = target();
    stale.commit = ObjectId("b".repeat(40));
    let attempt = Request::Open {
        target: stale,
        project: "coding".into(),
    };
    assert_eq!(h.execute("one", attempt, &c), Err(Failure::Stale));
    let recovered = h.execute("one", Request::Status, &c)?;
    assert_eq!(recovered["view"], opened["view"]);
    assert_ne!(recovered["ticket"], first);
    let other = h.execute("one", open("coding"), &c)?;
    let second = other["ticket"].as_str().unwrap();
    assert!(h.recheck("one", first, &c).is_err());
    let h = host(&"c".repeat(40))?;
    assert_eq!(h.execute("one", Request::Status, &c), Err(Failure::Stale));
    let fresh = h.execute("one", Request::Refresh, &c)?;
    assert_ne!(fresh["ticket"], second);
    assert!(h.recheck("one", second, &c).is_err());
    let third = fresh["ticket"].as_str().unwrap();
    h.execute("one", Request::Disconnect, &c)?;
    assert!(h.recheck("one", third, &c).is_err());
    assert!(serde_json::from_value::<Request>(json!({"action":"publish"})).is_err());
    let p = PrivateGit {
        files: files(),
        ..private()
    };
    let revoked = p.revoked.clone();
    let mismatch = Runtime {
        identity: Identity {
            tenant: "other".into(),
            ..identity
        },
        commit: ObjectId("a".repeat(40)),
    };
    let h = service(&state, p, allowed(&grant()), Some(mismatch))?;
    let view = h.execute("one", open("gtm"), &c)?;
    assert_eq!(view["view"]["runtime_mismatch"], true);
    assert!(view["view"]["deployed"].is_null());
    assert_eq!(view["view"]["local_apply"], false);
    revoked.store(true, Ordering::Release);
    assert_eq!(h.execute("one", Request::Status, &c), Err(Failure::Denied));
    let db = rusqlite::Connection::open(&state).unwrap();
    db.execute("UPDATE source_sessions SET expires=0", [])
        .unwrap();
    assert!(
        h.recheck("one", view["ticket"].as_str().unwrap(), &c)
            .is_err()
    );
    std::fs::remove_dir_all(dir).unwrap();
    Ok(())
}
#[test]
fn same_inventory_and_provenance_for_every_source() -> Reply<()> {
    let original = files();
    let c = ExecutionControl::default();
    for mode in ["verified", "missing", "forged", "stale", "restricted"] {
        let dir = checkout();
        let repo = dir.join("repo");
        std::fs::create_dir(&repo).unwrap();
        let mut assets = original.clone();
        for project in ["gtm", "coding"] {
            let path = format!("apps/{project}/studio.bindings.json");
            if mode == "missing" {
                assets.remove(&path);
            }
            if mode == "forged" {
                let mut v: serde_json::Value = serde_json::from_slice(&assets[&path]).unwrap();
                v["components"]["agent/forged"] = json!(["src/agent360_src/project.rs"]);
                assets.insert(path, v.to_string().into_bytes());
            }
        }
        let pin = commit_fixture(&repo, &assets);
        let mut baseline = None;
        for key in ["local", "github", "bitbucket", "azure", "private"] {
            let state = dir.join("sessions");
            let mut h = SourceHost::new("org".into(), "dev".into(), &state, None)?;
            let wrong = "e".repeat(40);
            let policy = |g: &Grant| {
                let mut grants = attest(
                    g,
                    key,
                    if mode == "stale" { &wrong } else { &pin },
                    &original,
                );
                if mode == "restricted" {
                    grants.truncate(1);
                    grants[0].paths = vec![
                        "src/agent360_src/project.rs".into(),
                        "src/agent360_src/table/leads.rs".into(),
                    ];
                }
                grants
            };
            let mut g = grant();
            g.instance = key.into();
            let mut t = Target {
                instance: key.into(),
                commit: ObjectId(pin.clone()),
                ..target()
            };
            match key {
                "local" => {
                    let local = Local::open(&repo)?;
                    g.repositories[0].id = local.identity().into();
                    h.register(g.clone(), policy(&g), local)?
                }
                "private" => h.register(
                    g.clone(),
                    policy(&g),
                    PrivateGit {
                        files: assets.clone(),
                        commit: pin.clone(),
                        ..private()
                    },
                )?,
                _ => {
                    let api = match key {
                        "github" => Cloud::GitHub,
                        "azure" => Cloud::Azure,
                        _ => Cloud::Bitbucket,
                    };
                    let (mut g, p, _, _) = cloud_fixture(api, assets.clone(), pin.clone());
                    g.instance = key.into();
                    t.locator = g.repositories[0].locator.clone();
                    h.register(g.clone(), policy(&g), p)?;
                }
            }
            let choices = h.execute(key, Request::Projects { target: t.clone() }, &c)?;
            assert_eq!(
                choices["projects"].as_array().unwrap().len(),
                if mode == "restricted" { 1 } else { 2 }
            );
            for project in ["gtm", "coding"] {
                let v = h.execute(
                    key,
                    Request::Open {
                        target: t.clone(),
                        project: project.into(),
                    },
                    &c,
                );
                if mode == "restricted" && project == "coding" {
                    assert_eq!(v, Err(Failure::Denied));
                    continue;
                }
                let view = v?["view"].clone();
                assert_eq!(view["verified"], matches!(mode, "verified" | "restricted"));
                if view["verified"] == false {
                    assert_eq!(view["local_apply"], false);
                    assert_eq!(view["remote_review"], false);
                }
                assert_eq!(view["binding"]["revision"]["commit"], pin);
                if project == "gtm" {
                    let common = json!([view["files"], view["components"]]);
                    assert_eq!(baseline.get_or_insert(common.clone()), &common);
                    if mode == "restricted" {
                        assert!(!common.to_string().contains("qualifications"));
                        assert_eq!(view["files"].as_array().unwrap().len(), 2);
                    }
                    if mode == "verified" {
                        for key in [
                            "table/leads",
                            "table/lead_qualifications",
                            "workspace/lead-reports",
                            "sandbox/report-builder",
                        ] {
                            assert!(
                                view["components"]
                                    .as_array()
                                    .unwrap()
                                    .iter()
                                    .any(|v| v["key"] == key && v["class"] == "definition")
                            )
                        }
                    }
                }
                assert!(!view.to_string().contains("compile_error!"));
            }
        }
        std::fs::remove_dir_all(dir).unwrap()
    }
    Ok(())
}

#[test]
fn changed_declaration_replacement_and_denial_invalidate_review() -> Reply<()> {
    let dir = checkout();
    let state = dir.join("state");
    let c = ExecutionControl::default();
    let permitted = attest(&grant(), "private", &"a".repeat(40), &files());
    let mut f = files();
    let host = service(
        &state,
        PrivateGit {
            files: f.clone(),
            extension: true,
            ..private()
        },
        permitted.clone(),
        None,
    )?;
    let opened = host.execute("a", open("gtm"), &c)?;
    let ticket = opened["ticket"].as_str().unwrap();
    assert!(host.recheck("a", ticket, &c)?.remote_review);
    f.insert(
        "apps/gtm/src/agent360_src/project.rs".into(),
        b"changed".to_vec(),
    );
    let changed = service(
        &state,
        PrivateGit {
            files: f,
            ..private()
        },
        permitted,
        None,
    )?;
    assert!(changed.recheck("a", ticket, &c).is_err());
    let mut replaced = grant();
    replaced.repositories[0].id = "new".into();
    let mut host = SourceHost::new("org".into(), "dev".into(), &state, None)?;
    host.register(replaced.clone(), allowed(&replaced), private())?;
    assert!(host.recheck("a", ticket, &c).is_err());
    let expired = Grant {
        expires_ms: 1,
        ..grant()
    };
    let mut host = SourceHost::new("org".into(), "dev".into(), &state, None)?;
    host.register(expired.clone(), allowed(&expired), private())?;
    assert!(host.recheck("a", ticket, &c).is_err());
    std::fs::remove_dir_all(dir).unwrap();
    Ok(())
}
#[test]
fn outages_and_invalid_provider_responses_are_redacted() -> Reply<()> {
    struct Offline(bool);
    impl Transport for Offline {
        fn get(&self, _: &str, _: bool) -> Reply<Response> {
            if self.0 {
                return Err(Failure::Unavailable);
            }
            Ok(Response {
                body: b"private provider response with credentials".to_vec(),
                continuation: None,
            })
        }
    }
    let dir = checkout();
    let c = ExecutionControl::default();
    for offline in [true, false] {
        let mut h = SourceHost::new("org".into(), "dev".into(), &dir.join("db"), None)?;
        let g = grant();
        let provider =
            Hosted::with_transport(Cloud::GitHub, g.installation.clone(), Offline(offline));
        h.register(g.clone(), allowed(&g), provider)?;
        let e = h.execute("id", open("gtm"), &c).unwrap_err();
        assert_eq!(
            e,
            if offline {
                Failure::Unavailable
            } else {
                Failure::Invalid
            }
        );
        assert!(!format!("{e:?}").contains("private"));
    }
    std::fs::remove_dir_all(dir).unwrap();
    Ok(())
}
#[test]
fn standalone_project_and_trusted_deployment_are_separate() -> Reply<()> {
    let dir = checkout();
    let c = ExecutionControl::default();
    let mut data = files();
    data.remove("agent360.workspace.toml");
    let mut grants = attest(&grant(), "private", &"a".repeat(40), &data);
    grants.truncate(1);
    let runtime = Runtime {
        identity: grants[0].evidence.as_ref().unwrap().identity.clone(),
        commit: ObjectId("f".repeat(40)),
    };
    let h = service(
        &dir.join("sessions"),
        PrivateGit {
            files: data,
            ..private()
        },
        grants,
        Some(runtime),
    )?;
    let v = h.execute("id", open("gtm"), &c)?;
    assert_eq!(v["view"]["verified"], true);
    assert_eq!(v["view"]["deployed"], "f".repeat(40));
    assert_eq!(v["view"]["binding"]["revision"]["commit"], "a".repeat(40));
    std::fs::remove_dir_all(dir).unwrap();
    Ok(())
}
#[test]
fn interrupted_refresh_keeps_only_a_revalidatable_pin() -> Reply<()> {
    let dir = checkout();
    let state = dir.join("state");
    let c = ExecutionControl::default();
    let host = |rev: &str| {
        service(
            &state,
            PrivateGit {
                files: files(),
                commit: rev.into(),
                ..private()
            },
            allowed(&grant()),
            None,
        )
    };
    let h = host(&"a".repeat(40))?;
    let opened = h.execute("tab", open("gtm"), &c)?;
    // Interrupt after the session fence but before the new result can commit.
    let db = rusqlite::Connection::open(&state).unwrap();
    db.execute_batch(
        "CREATE TRIGGER interrupt BEFORE UPDATE OF expires ON source_sessions
        BEGIN SELECT RAISE(ABORT,'interrupted'); END;",
    )
    .unwrap();
    assert_eq!(
        h.execute("tab", Request::Refresh, &c),
        Err(Failure::Unavailable)
    );
    db.execute_batch("DROP TRIGGER interrupt").unwrap();
    drop(db);
    let ticket = opened["ticket"].as_str().unwrap();
    assert!(matches!(h.recheck("tab", ticket, &c), Err(Failure::Stale)));
    let restored = h.execute("tab", Request::Status, &c)?;
    assert_eq!(restored["view"], opened["view"]);
    assert_ne!(restored["ticket"], opened["ticket"]);
    assert_eq!(
        host(&"b".repeat(40))?.execute("tab", Request::Status, &c),
        Err(Failure::Stale)
    );
    std::fs::remove_dir_all(dir).unwrap();
    Ok(())
}

#[test]
fn github_user_inventory_intersects_installation_and_host_grant() -> Reply<()> {
    struct User;
    impl Transport for User {
        fn get(&self, url: &str, _: bool) -> Reply<Response> {
            assert_eq!(
                url,
                "https://api.github.com/user/installations/123/repositories?per_page=100&page=1"
            );
            Ok(Response {
                body: json!({"repositories":[
                    {"id":42,"full_name":"engineering/mono"},
                    {"id":43,"full_name":"engineering/renamed"},
                    {"id":44,"full_name":"engineering/outside"}
                ]})
                .to_string()
                .into_bytes(),
                continuation: None,
            })
        }
    }
    let mut g = grant();
    g.installation = "123".into();
    g.review = true;
    g.repositories = vec![
        Repository {
            id: "42".into(),
            locator: "engineering/mono".into(),
        },
        Repository {
            id: "43".into(),
            locator: "engineering/old".into(),
        },
        Repository {
            id: "45".into(),
            locator: "engineering/hidden".into(),
        },
    ];
    let c = ExecutionControl::default();
    let mut p = Hosted::with_transport(Cloud::GitHub, g.installation.clone(), User);
    p.restrict_github_user(&mut g, &c)?;
    assert_eq!(g.repositories.len(), 1);
    assert_eq!(g.repositories[0].id, "42");
    assert!(!g.review && !g.local_apply);
    assert_eq!(p.lookup(&g, &g.repositories[0], &c)?, g.repositories[0]);
    Ok(())
}
