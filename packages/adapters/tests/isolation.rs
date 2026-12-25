use agent360_adapters::isolation::*;
use agent360_core::{Result, unix_time_ms};
use std::collections::BTreeMap;

fn grant(scope: &str, caps: &[&str]) -> Grant {
    Grant::issue(scope, unix_time_ms() + 60000, caps).unwrap()
}

#[test]
fn skill_pins_resources_and_intersects_permissions() -> Result<()> {
    let mut skill = Skill {
        version: "1".into(),
        instructions: "use a guide".into(),
        resources: BTreeMap::from([("guide".into(), "v1".into())]),
        capabilities: ["read".into(), "play".into()].into(),
    };
    let pin = skill.digest()?;
    let authority = grant(&pin, &["activate", "read", "write"]);
    let active = skill.activate(&pin, &authority)?;
    assert_eq!(active.resource("guide")?, "v1");
    active.authorize("read")?;
    for cap in ["play", "write"] {
        assert!(active.authorize(cap).is_err())
    }
    skill.resources.insert("guide".into(), "changed".into());
    assert!(skill.activate(&pin, &authority).is_err());
    let updated = skill.digest()?;
    assert!(skill.activate(&updated, &authority).is_err());
    let fresh = grant(&updated, &["activate"]);
    let context = skill.activate(&updated, &fresh)?;
    fresh.revoke();
    assert!(context.instructions().is_err());
    Ok(())
}
fn workspace(write: bool) -> Workspace {
    Workspace::mount(
        "project",
        write,
        BTreeMap::from([("keep".into(), Artifact::File("original".into()))]),
    )
    .unwrap()
}
fn changes(text: &str) -> Files {
    BTreeMap::from([("src/test.rs".into(), text.into())])
}
#[test]
fn artifact_mount_rejects_links_aliases_foreign_and_expired_handles() -> Result<()> {
    let mut ws = workspace(false);
    let g = grant("project", &["read", "write"]);
    assert!(ws.open(&grant("other", &["read"]), "keep").is_err());
    assert!(
        Workspace::mount(
            "project",
            true,
            BTreeMap::from([
                ("src".into(), Artifact::Symlink("../outside".into())),
                ("src/target".into(), Artifact::File("write".into()))
            ])
        )
        .is_err()
    );
    for path in [
        "../target",
        "a//target",
        "/target",
        "a/../target",
        "a\\target",
    ] {
        assert!(
            ws.propose(&g, [(path.into(), "write".into())].into())
                .is_err()
        )
    }
    let patch = ws.propose(&g, changes("draft"))?;
    let approval = patch.review(|_| true)?;
    assert!(ws.apply(&g, patch, approval).is_err());
    assert_eq!(ws.open(&g, "keep")?, "original");
    g.revoke();
    assert!(ws.open(&g, "keep").is_err());
    Ok(())
}
#[test]
fn reviewed_patch_is_atomic_and_audited() -> Result<()> {
    let mut ws = workspace(true);
    let g = grant("project", &["read", "write"]);
    let mut stale = ws.propose(&g, changes("stale"))?;
    stale.changes.insert("other".into(), "forbidden".into());
    let reviewed = stale.review(|_| true)?;
    let mut altered = ws.propose(&g, changes("version"))?;
    let approval = altered.review(|_| true)?;
    altered.changes.insert("keep".into(), "new".into());
    assert!(ws.apply(&g, altered, approval).is_err());
    let accepted = ws.propose(&g, changes("accepted"))?;
    assert!(accepted.review(|_| false).is_err());
    let proof = accepted.review(|p| p.revision == 0 && p.changes == changes("accepted"))?;
    let digest = accepted.digest()?;
    assert_eq!(ws.apply(&g, accepted, proof)?.digest, digest);
    assert!(ws.apply(&g, stale, reviewed).is_err());
    assert_eq!(ws.history(&g)?.len(), 1);
    assert_eq!(ws.history(&g)?[0].revision, 1);
    assert_eq!(ws.open(&g, "src/test.rs")?, "accepted");
    assert_eq!(ws.open(&g, "keep")?, "original");
    assert!(ws.open(&g, "other").is_err());
    Ok(())
}
#[test]
fn browser_checks_each_effect_and_partitions_cookies() -> Result<()> {
    let url = reqwest::Url::parse("https://example.invalid/form").unwrap();
    let mut first = BrowserSession::new("one", grant("one", &["browse"]), &url)?;
    first.perform(
        "one",
        &url,
        |_, _| true,
        |_, cookie| {
            assert!(cookie.is_none());
            Ok(((), Some("session".into())))
        },
    )?;
    for (scope, allowed, target) in [
        ("two", true, url.clone()),
        ("one", false, url.clone()),
        (
            "one",
            true,
            reqwest::Url::parse("https://other.invalid").unwrap(),
        ),
    ] {
        assert!(
            first
                .perform::<()>(scope, &target, |_, _| allowed, |_, _| panic!())
                .is_err()
        );
    }
    first.perform(
        "one",
        &url,
        |_, _| true,
        |_, cookie| {
            assert_eq!(cookie, Some("session"));
            Ok(((), None))
        },
    )?;
    let mut second = BrowserSession::new("two", grant("two", &["browse"]), &url)?;
    assert!(
        second
            .perform::<()>("two", &url, |_, _| false, |_, _| panic!())
            .is_err()
    );
    second.perform(
        "two",
        &url,
        |_, _| true,
        |_, cookie| {
            assert!(cookie.is_none());
            Ok(((), None))
        },
    )?;
    second.close();
    assert!(
        second
            .perform::<()>("two", &url, |_, _| true, |_, _| panic!())
            .is_err()
    );
    Ok(())
}
#[test]
fn audio_requires_permission_bounds_and_discards_every_queue() -> Result<()> {
    use Channel::*;
    let mut listen = VoiceSession::new("listen", grant("listen", &["audio", "play"]))?;
    assert!(listen.send("listen", Capture, &[1]).is_err());
    let g = grant("run", &["audio", "record", "synthesize", "play"]);
    let mut session = VoiceSession::new("run", g.clone())?;
    assert!(session.send("other", Capture, &[1]).is_err());
    for channel in [Capture, Synthesis, Playback] {
        assert!(session.send("run", channel, &[0; 16385]).is_err());
        for _ in 0..16 {
            session.send("run", channel, &[1])?
        }
        assert!(session.send("run", channel, &[1]).is_err());
    }
    assert_eq!(session.buffered(), 48);
    session.interrupt();
    assert_eq!(session.buffered(), 0);
    for channel in [Capture, Synthesis, Playback] {
        session.send("run", channel, &[2])?
    }
    g.revoke();
    assert!(session.next_frame("run", Playback).is_err());
    assert!(session.send("run", Capture, &[3]).is_err());
    assert_eq!(session.buffered(), 0);
    Ok(())
}
#[test]
#[ignore = "requires Docker with a trusted local Linux image"]
fn isolated_jobs_enforce_limits_and_leave_sibling_running() -> Result<()> {
    let sandbox = Sandbox::local(&std::env::var("AGENT360_TEST_IMAGE").unwrap())?;
    let g = grant("run", &["sandbox"]);
    assert!(sandbox.spawn("run", &g, "exit 0", 1, true).is_err());
    assert!(sandbox.spawn("foreign", &g, "exit 0", 1, false).is_err());
    let runaway = sandbox.spawn("run", &g, "sleep 30 & wait", 1, false)?;
    let sibling = sandbox.spawn(
        "run",
        &g,
        r#"set -eu
test "$(id -u)" = 65534
test ! -e /sys/class/net/eth0
if touch /tmp/file; then exit 1; fi
test "$(cat /sys/fs/cgroup/memory.max)" = 67108864
test "$(cat /sys/fs/cgroup/cpu.max)" = "25000 100000"
test "$(cat /sys/fs/cgroup/pids.max)" = 32
sleep 2"#,
        8,
        false,
    )?;
    assert_eq!(runaway.wait()?, Outcome::TimedOut);
    assert_eq!(sibling.wait()?, Outcome::Exited(0));
    Ok(())
}

#[test]
#[ignore = "requires AGENT360_TEST_RENDER_IMAGE pointing to a local pinned Python 3 image"]
fn isolated_renderer_is_bounded_and_revocable() -> Result<()> {
    let image = std::env::var("AGENT360_TEST_RENDER_IMAGE").unwrap();
    let sandbox = Sandbox::local(&image)?;
    let lease = grant("report", &["sandbox"]);
    let input = r#"{"qualified":true}"#;
    let text = sandbox.format_json("report", &lease, input, 128, 5000, || true)?;
    assert!(text.contains("\n"));
    assert!(
        sandbox
            .format_json("report", &lease, input, 4, 5000, || true)
            .is_err()
    );
    assert!(
        sandbox
            .format_json("report", &lease, input, 128, 1, || true)
            .is_err()
    );
    assert!(
        sandbox
            .format_json("other", &lease, input, 128, 5000, || true)
            .is_err()
    );
    let polls = std::cell::Cell::new(0);
    assert!(
        sandbox
            .format_json("report", &lease, input, 128, 5000, || {
                polls.set(polls.get() + 1);
                if polls.get() >= 3 {
                    lease.revoke();
                }
                true
            })
            .is_err()
    );
    assert!(
        sandbox
            .format_json("report", &lease, input, 128, 5000, || true)
            .is_err()
    );
    Ok(())
}
