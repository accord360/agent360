use agent360_sdk::{MemoryRunStore, Result, SqliteStore, StateStore, triggers::*};
#[test]
fn retry_across_restart_and_offset_change() -> Result<()> {
    let file = std::env::temp_dir().join(agent360_core::telemetry::TraceContext::fresh().trace_id);
    let schedule = Schedule {
        timezone: "fixture".into(),
        offsets: [(0, 0), (7200, -3600)].into(),
        expression: "0 0 * * * *".into(),
        missed: Missed::CatchUp,
    };
    let allow =
        |tenant: &str, source: &str, target: &str| tenant == "a" && source == "s" && target == "t";
    let db = SqliteStore::open(&file)?;
    let queue = ScheduleStore::new(&db, "app", "tick")?;
    assert!(queue.due(&schedule, 1)?.1.is_empty());
    let ack = Inbox::new(&db, "a", "s", &allow)?.push("a", "t", "one", "ref")?;
    let (rev, batch) = queue.due(&schedule, 10800)?;
    assert_eq!(batch, [3600, 7200, 10800]);
    drop(db);
    let db = SqliteStore::open(&file)?;
    let queue = ScheduleStore::new(&db, "app", "tick")?;
    assert_eq!(queue.due(&schedule, 10700)?, (rev, batch));
    queue.acknowledge(rev)?;
    assert!(queue.acknowledge(rev).is_err());
    assert!(queue.due(&schedule, 10800)?.1.is_empty());
    let skip = Schedule {
        missed: Missed::Skip,
        ..schedule
    };
    let queue = ScheduleStore::new(&db, "app", "skip")?;
    queue.due(&skip, 1)?;
    assert_eq!(queue.due(&skip, 10800)?.1, [10800]);
    let inbox = Inbox::new(&db, "a", "s", &allow)?;
    assert_eq!(inbox.push("a", "t", "one", "ref")?, ack);
    assert!(inbox.push("a", "t", "one", "other").is_err());
    assert!(inbox.push("b", "t", "one", "ref").is_err());
    assert!(inbox.push("a", "other", "one", "ref").is_err());
    assert_eq!(db.list(r#"["inbox-v1","a","t"]"#)?.len(), 1);
    assert!(ScheduleStore::new(&MemoryRunStore::default(), "app", "t").is_err());
    std::fs::remove_file(file).unwrap();
    Ok(())
}
