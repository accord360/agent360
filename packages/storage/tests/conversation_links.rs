use agent360_storage::SqliteStore;

#[test]
fn sqlite_reopen_backfills_scoped_turns_and_removes_expired_links() {
    let path = std::env::temp_dir().join(format!(
        "conversation-{}.sqlite",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    ));
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch(include_str!("../migrations/sqlite.sql"))
            .unwrap();
        db.execute_batch(include_str!("conversation_fixture.sql"))
            .unwrap();
    }
    for _ in 0..2 {
        drop(SqliteStore::open(&path).unwrap());
        let db = rusqlite::Connection::open(&path).unwrap();
        let rows = db
            .prepare(
                "SELECT workflow_run_id,role FROM workflow_run_messages ORDER BY position_index",
            )
            .unwrap()
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(
            rows,
            [
                ("a".into(), "incoming".into()),
                ("a".into(), "reply".into()),
                ("b".into(), "incoming".into()),
                ("b".into(), "reply".into())
            ]
        );
    }
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA foreign_keys=ON;UPDATE agent360_state SET value=json_set(value,'$.context.user_id','another') WHERE state_id='a';").unwrap();
    let count = || {
        db.query_row("SELECT count(*) FROM workflow_run_messages", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap()
    };
    assert_eq!(count(), 2);
    db.execute_batch("DELETE FROM agent360_state WHERE state_id='b';")
        .unwrap();
    assert_eq!(count(), 0);
    db.execute_batch("UPDATE agent360_state SET value=json_set(value,'$.messages',json('[]')) WHERE state_id='c';").unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM conversation_messages", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    db.execute_batch("DELETE FROM agent360_state WHERE state_id='c';")
        .unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM conversations", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    drop(db);
    std::fs::remove_file(path).unwrap();
}
#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn postgres_reopens_scoped_history_in_rolled_back_schema() {
    let mut db = postgres::Client::connect(
        &std::env::var("AGENT360_TEST_POSTGRES").unwrap(),
        postgres::NoTls,
    )
    .unwrap();
    let mut tx = db.transaction().unwrap();
    tx.batch_execute(
        "CREATE SCHEMA studio_projection_check; SET LOCAL search_path TO studio_projection_check;",
    )
    .unwrap();
    let base = include_str!("../migrations/postgres.sql")
        .lines()
        .filter(|line| !matches!(*line, "BEGIN;" | "COMMIT;"))
        .collect::<Vec<_>>()
        .join("\n");
    tx.batch_execute(&base).unwrap();
    tx.batch_execute(include_str!("conversation_fixture.sql"))
        .unwrap();
    for _ in 0..2 {
        tx.batch_execute(include_str!("../migrations/conversations.sql"))
            .unwrap();
        tx.batch_execute(include_str!("../migrations/conversations_postgres.sql"))
            .unwrap();
        assert_eq!(
            tx.query_one("SELECT count(*) FROM workflow_run_messages", &[])
                .unwrap()
                .get::<_, i64>(0),
            4
        );
    }
    tx.execute("UPDATE agent360_state SET value=jsonb_set(value::jsonb,'{messages}','[]')::text WHERE scope='conversations'",&[]).unwrap();
    assert_eq!(
        tx.query_one("SELECT count(*) FROM workflow_run_messages", &[])
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    tx.rollback().unwrap();
}
