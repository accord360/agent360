use agent360_core::{Result, StateStore, unix_time_ms};
use agent360_runtime::durable::*;
use agent360_storage::{MemoryRunStore, PostgresStore, SqliteStore};
use std::{path::PathBuf, sync::Barrier, thread, time::Duration};
fn path() -> PathBuf {
    std::env::temp_dir().join(format!(
        "turn-{}.sqlite",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    ))
}
fn allow(_: &str, _: Access<'_>) -> bool {
    true
}
fn queue(db: &dyn StateStore) -> Result<Queue<'_>> {
    Queue::open(db, "tenant", "app", "caller", "v1", "p1", &allow)
}
fn action(id: &str, kind: Kind) -> Action {
    Action {
        id: id.into(),
        capability: "allowed".into(),
        kind,
        input_ref: "vault:ref".into(),
        approval: false,
    }
}
fn admission() -> Admission {
    Admission {
        owner: "caller".into(),
        agent: "fixture".into(),
        policy: "p1".into(),
        release: "v1".into(),
        input_ref: "private".into(),
        calls: 3,
        deadline_ms: unix_time_ms() + 60000,
        grants: ["allowed".into()].into(),
        first: action("tool", Kind::Tool),
    }
}
fn outcome(next: Option<Action>) -> Outcome {
    Outcome {
        receipt_ref: "saved".into(),
        next,
    }
}
fn exercise<S: StateStore>(open: impl Fn() -> Result<S> + Sync) -> Result<()> {
    let db = open()?;
    let q = queue(&db)?;
    // Stage an entire next revision, then reject it at the write boundary.
    let state = serde_json::json!({"events":[1],"checkpoint":1,"outbox":[]});
    let staged = serde_json::json!({"events":[1,2],"checkpoint":2,"outbox":["send"]});
    db.compare_exchange("test-commit", "row", None, state.clone())?;
    assert!(
        db.commit_before("test-commit", "row", 1, 1, staged.clone())
            .is_err()
    );
    let previous = open()?.load("test-commit", "row")?.unwrap();
    assert_eq!(previous.revision, 1);
    assert_eq!(previous.value, state);
    db.commit_before(
        "test-commit",
        "row",
        1,
        unix_time_ms() + 2000,
        staged.clone(),
    )?;
    assert!(
        db.commit_before("test-commit", "row", 1, unix_time_ms() + 2000, state)
            .is_err()
    );
    assert_eq!(open()?.load("test-commit", "row")?.unwrap().value, staged);
    let a = admission();
    let id = "root";
    let rev = q.admit(id, a.clone())?;
    assert_eq!(q.admit(id, a.clone())?, rev);
    let mut altered = a;
    altered.input_ref = "changed".into();
    assert!(q.admit(id, altered).is_err());
    assert!(!format!("{:?}", q.inspect(id)?).contains("private"));
    let mut s = q.subscribe(id, "ui")?;
    assert_eq!(s.poll()?.len(), 1);
    s.acknowledge(1)?;
    assert!(s.acknowledge(2).is_err());
    let barrier = Barrier::new(2);
    let race = |worker| -> Result<_> {
        let db = open()?;
        let q = queue(&db)?;
        barrier.wait();
        q.claim(id, worker, 300)
    };
    let old = thread::scope(|t| {
        let a = t.spawn(|| race("a"));
        let b = t.spawn(|| race("b"));
        let mut winners = [a.join().unwrap(), b.join().unwrap()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        assert_eq!(winners.len(), 1);
        winners.pop().unwrap()
    });
    let mut calls = 0;
    q.recover(&old, |d| {
        assert_eq!(d.action.kind, Kind::Tool);
        calls += 1;
        Ok(outcome(Some(action("model", Kind::Model))))
    })?;
    thread::sleep(Duration::from_millis(330));
    let reopened = open()?;
    let new = queue(&reopened)?;
    let lease = new.claim(id, "replacement", 2000)?;
    assert!(q.recover(&old, |_| panic!()).is_err());
    new.recover(&lease, |d| {
        assert_eq!(d.previous["tool"], "saved");
        assert_eq!(d.action.kind, Kind::Model);
        Ok(outcome(Some(action("delivery", Kind::Delivery))))
    })?;
    assert_eq!(calls, 1);
    let mut sub = new.subscribe(id, "ui")?;
    let caught = sub.poll()?;
    assert_eq!(
        caught.iter().map(|e| e.sequence).collect::<Vec<_>>(),
        [2, 3, 4, 5]
    );
    sub.acknowledge(5)?;
    assert!(new.subscribe(id, "ui")?.poll()?.is_empty());
    assert!(
        new.recover(&lease, |_| Err(agent360_core::Error("lost ack".into())))
            .is_err()
    );
    assert!(new.recover(&lease, |_| panic!()).is_err());
    assert_eq!(new.inspect(id)?.phase, Phase::InFlight);
    let rev = new.inspect(id)?.revision;
    assert!(
        reopened
            .commit_before("unknown", "none", rev, 0, serde_json::Value::Null)
            .is_err()
    );
    let reopen = open()?;
    let q = queue(&reopen)?;
    assert_eq!(q.inspect(id)?.revision, rev);
    assert!(q.claim(id, "again", 1000).is_err());
    assert!(
        Queue::open(&reopen, "tenant", "app", "caller", "v2", "p1", &allow)?
            .inspect(id)
            .is_err()
    );
    assert!(
        Queue::open(&reopen, "other", "app", "caller", "v1", "p1", &allow)?
            .inspect(id)
            .is_err()
    );
    Ok(())
}
#[test]
fn sqlite_race_reopen_gap_and_uncertainty() -> Result<()> {
    let file = path();
    exercise(|| SqliteStore::open(&file))?;
    std::fs::remove_file(file).unwrap();
    Ok(())
}
#[test]
#[ignore = "requires isolated AGENT360_TEST_POSTGRES"]
fn postgres_reopen_and_race() -> Result<()> {
    exercise(|| PostgresStore::connect_local(&std::env::var("AGENT360_TEST_POSTGRES").unwrap()))
}

#[test]
fn approval_fork_cancellation_and_revocation() -> Result<()> {
    assert!(queue(&MemoryRunStore::default()).is_err());
    assert!(queue(&SqliteStore::open(":memory:")?).is_err());
    let file = path();
    let db = SqliteStore::open(&file)?;
    let q = queue(&db)?;
    let mut spec = admission();
    spec.first.approval = true;
    let rev = q.admit("root", spec)?;
    let approved = q.resume("root", rev, "tool", true)?;
    let child = q.fork("root", approved, "copy")?;
    assert_eq!(q.inspect("copy")?.parent, Some(("root".into(), approved)));
    assert_eq!(q.inspect("root")?.revision, approved);
    assert!(q.claim("copy", "worker", 100).is_err());
    q.cancel("copy", child)?;
    assert!(q.resume("copy", child, "tool", true).is_err());
    assert_eq!(q.inspect("copy")?.phase, Phase::Cancelled);
    let l = q.claim("root", "worker", 2000)?;
    let denied = Queue::open(&db, "tenant", "app", "caller", "v1", "p1", &|_, a| {
        !matches!(a, Access::Execute(_))
    })?;
    assert!(denied.recover(&l, |_| panic!()).is_err());
    assert_eq!(q.inspect("root")?.remaining, 3);
    let foreign = Queue::open(&db, "other", "app", "caller", "v1", "p1", &allow)?;
    foreign.admit("root", admission())?;
    let _ = foreign.claim("root", "worker", 1000)?;
    assert!(foreign.recover(&l, |_| panic!()).is_err());
    q.recover(&l, |_| Ok(outcome(None)))?;
    assert_eq!(q.inspect("root")?.phase, Phase::Completed);
    std::fs::remove_file(file).unwrap();
    Ok(())
}
#[test]
fn crash_worker() {
    let Some(path) = std::env::var_os("A360_KILL_TEST_PATH") else {
        return;
    };
    let db = SqliteStore::open(path).unwrap();
    let q = queue(&db).unwrap();
    let l = q.claim("crash", "owner", 150).unwrap();
    q.recover(&l, |_| Ok(outcome(Some(action("send", Kind::Delivery)))))
        .unwrap();
    if std::env::var_os("A360_KILL_DURING_EFFECT").is_some() {
        let _ = q.recover(&l, |_| std::process::exit(72));
    }
    std::process::exit(71)
}
#[test]
fn process_death_and_restored_copy() -> Result<()> {
    for during in [false, true] {
        let file = path();
        queue(&SqliteStore::open(&file)?)?.admit("crash", admission())?;
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", "crash_worker"])
            .env("A360_KILL_TEST_PATH", &file);
        if during {
            cmd.env("A360_KILL_DURING_EFFECT", "1");
        }
        assert_eq!(
            cmd.status().unwrap().code(),
            Some(if during { 72 } else { 71 })
        );
        thread::sleep(Duration::from_millis(180));
        let before = queue(&SqliteStore::open(&file)?)?.inspect("crash")?;
        assert_eq!(before.remaining, if during { 1 } else { 2 });
        let backup = path();
        std::fs::copy(&file, &backup).unwrap();
        let db = SqliteStore::open(&backup)?;
        let q = queue(&db)?;
        if during {
            assert!(q.claim("crash", "new", 1000).is_err());
            q.reconcile("crash", before.revision, "send", outcome(None))?;
        } else {
            let l = q.claim("crash", "new", 1000)?;
            q.recover(&l, |d| {
                assert_eq!(d.previous["tool"], "saved");
                Ok(outcome(None))
            })?;
        }
        assert_eq!(q.inspect("crash")?.phase, Phase::Completed);
        assert_eq!(
            queue(&SqliteStore::open(&file)?)?
                .inspect("crash")?
                .revision,
            before.revision
        );
        for f in [file, backup] {
            std::fs::remove_file(f).unwrap();
        }
    }
    Ok(())
}
