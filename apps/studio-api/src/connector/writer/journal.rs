//! Persist the intent before the first filesystem operation. Any unfinished
//! journal blocks all later writes until an operator reconciles the backups.
use super::*;
pub(super) fn open(path: &Path) -> Result<Connection> {
    let existed = io(path.try_exists())?;
    let db = sql(Connection::open(path))?;
    let version: i64 = sql(db.query_row("PRAGMA user_version", [], |r| r.get(0)))?;
    require(matches!(version, 0 | 1))?;
    if existed {
        for table in [
            "agent360_source_reviews",
            "agent360_source_audit",
            "drafts",
            "recovery",
        ] {
            require(
                sql(db.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |row| row.get::<_, i64>(0),
                ))? == 1,
            )?;
        }
        clean(&db)?;
    }
    sql(db.execute_batch(include_str!(
        "../../../../../packages/storage/migrations/source_reviews.sql"
    )))?;
    sql(db.execute_batch("PRAGMA synchronous=FULL; PRAGMA secure_delete=ON;
 CREATE TABLE IF NOT EXISTS recovery(slot INTEGER PRIMARY KEY,scope TEXT,entries TEXT,done INTEGER);
 CREATE TABLE IF NOT EXISTS drafts(id TEXT PRIMARY KEY,payload TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS studio_tickets(id TEXT PRIMARY KEY,signature TEXT NOT NULL,until_ms INTEGER NOT NULL);
 PRAGMA user_version=1;"))?;
    sql(db.prepare("SELECT id,payload FROM drafts"))?;
    sql(db.prepare("SELECT slot,scope,entries,done FROM recovery"))?;
    sql(db.prepare("SELECT signature,until_ms FROM studio_tickets WHERE id=?"))?;
    Ok(db)
}
pub(super) fn clean(db: &Connection) -> Result<()> {
    if sql(db.query_row("SELECT count(*) FROM recovery", [], |r| r.get::<_, i64>(0)))? != 0 {
        return Err(STALE);
    }
    Ok(())
}
pub(super) fn draft(db: &Connection, id: &str) -> Result<Value> {
    let row = sql(db
        .query_row("SELECT payload FROM drafts WHERE id=?", [id], |r| {
            r.get::<_, String>(0)
        })
        .optional())?;
    match row {
        None => Ok(Value::Null),
        Some(body) => {
            let v: Value = serde_json::from_str(&body).map_err(|_| STALE)?;
            require(v["revision"].is_string() && v["edits"].is_array())?;
            Ok(v)
        }
    }
}
fn record(
    db: &Connection,
    slot: &str,
    scope: &str,
    actor: &str,
    ctx: &Value,
    state: &str,
    draft: &Value,
) -> Result<()> {
    if draft.is_null() {
        sql(db.execute("DELETE FROM drafts WHERE id=?", [slot]))?;
    } else {
        sql(db.execute(
            "INSERT OR REPLACE INTO drafts VALUES(?,?)",
            params![slot, draft.to_string()],
        ))?;
    }
    sql(db.execute(
        "INSERT OR REPLACE INTO agent360_source_reviews VALUES(?,?,?,?,?,?,?,?,?)",
        params![
            scope,
            actor,
            slot,
            draft["revision"].as_str().unwrap_or(""),
            field(ctx, "commit")?,
            field(ctx, "identity")?,
            field(ctx, "repository")?,
            state,
            (now() as i64)
        ],
    ))?;
    sql(db.execute(
        "INSERT INTO agent360_source_audit VALUES(?,?,?,?,?,?,?)",
        params![random(), scope, actor, "local", slot, state, (now() as i64)],
    ))?;
    Ok(())
}
pub(super) fn save(
    db: &Connection,
    slot: &str,
    scope: &str,
    actor: &str,
    ctx: &Value,
    state: &str,
    draft: &Value,
) -> Result<()> {
    let tx = sql(db.unchecked_transaction())?;
    record(&tx, slot, scope, actor, ctx, state, draft)?;
    sql(tx.commit())
}
pub(super) fn issue(db: &Connection, signature: &str) -> Result<String> {
    sql(db.execute(
        "DELETE FROM studio_tickets WHERE until_ms<=?",
        [(now() as i64)],
    ))?;
    require(
        sql(
            db.query_row("SELECT count(*) FROM studio_tickets", [], |r| {
                r.get::<_, i64>(0)
            }),
        )? < 512,
    )?;
    let id = random();
    sql(db.execute(
        "INSERT INTO studio_tickets VALUES(?,?,?)",
        params![digest(&id), signature, (now() as i64) + 120000],
    ))?;
    Ok(id)
}
pub(super) fn claim(
    db: &mut Connection,
    ticket: &str,
    signature: &str,
    scope: &str,
    diff: &[Value],
) -> Result<()> {
    let tx = sql(db.transaction())?;
    if sql(tx.execute(
        "DELETE FROM studio_tickets WHERE id=? AND signature=? AND until_ms>?",
        params![digest(ticket), signature, (now() as i64)],
    ))? != 1
    {
        return Err(STALE);
    }
    clean(&tx)?;
    let records = diff
        .iter()
        .map(|d| json!({"path":d["path"],"before":d["text"],"after":d["next"],"backup":suffix(d)}))
        .collect::<Vec<_>>();
    sql(tx.execute(
        "INSERT INTO recovery VALUES(1,?,?,0)",
        params![scope, json!(records).to_string()],
    ))?;
    sql(tx.commit())
}
pub(super) fn finish(
    db: &mut Connection,
    slot: &str,
    scope: &str,
    actor: &str,
    ctx: &Value,
) -> Result<()> {
    let tx = sql(db.transaction())?;
    record(&tx, slot, scope, actor, ctx, "applied", &Value::Null)?;
    sql(tx.execute("DELETE FROM recovery WHERE slot=1 AND scope=?", [scope]))?;
    sql(tx.commit())
}
fn suffix(d: &Value) -> String {
    format!(".studio-{}.old", &hash(d.clone())[..24])
}
impl Writer {
    pub(super) fn apply(&self, diff: &[Value], ctx: &Value, settings: bool) -> Result<()> {
        let base = self.base();
        let mut backups = Vec::new();
        for change in diff {
            let (commit, branch) = self.heads()?;
            let granted = branch == self.target
                || (settings && self.settings_branch.as_ref() == Some(&branch));
            if commit != ctx["commit"] || branch != ctx["branch"] || !granted {
                return Err(STALE);
            }
            let file = field(change, "path")?
                .strip_prefix(&self.prefix())
                .ok_or(DENIED)?;
            let dest = private_file(&base, file)?;
            let parent = dest.parent().ok_or(DENIED)?;
            if !parent.exists() {
                io(fs::create_dir(parent))?;
                require(io(parent.canonicalize())? == parent)?;
            }
            let before = change["text"].as_str();
            if read(&base, file)?.as_deref() != before {
                return Err(STALE);
            }
            let tmp = parent.join(format!(".studio-{}", random()));
            let mut output = io(fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o644)
                .open(&tmp))?;
            io(output.write_all(field(change, "next")?.as_bytes()))?;
            if let Some(orig) = before {
                let backup = parent.join(format!(
                    "{}{}",
                    dest.file_name().unwrap().to_str().ok_or(INVALID)?,
                    suffix(change)
                ));
                let md = io(dest.symlink_metadata())?;
                io(output.set_permissions(fs::Permissions::from_mode(md.mode() & 0o777)))?;
                io(output.sync_all())?;
                // Capture the reviewed inode before replacing it. Hard-link placement
                // below refuses a competing create, even between these two operations.
                io(fs::hard_link(&dest, &backup))?;
                if io(backup.symlink_metadata())?.ino() != md.ino()
                    || io(fs::read_to_string(&backup))? != orig
                    || io(dest.symlink_metadata())?.ino() != md.ino()
                {
                    return Err(STALE);
                }
                io(fs::remove_file(&dest))?;
                backups.push(backup);
            } else {
                io(output.sync_all())?;
            }
            io(fs::hard_link(&tmp, &dest))?;
            io(fs::remove_file(tmp))?;
            io(io(fs::File::open(parent))?.sync_all())?;
        }
        for b in backups {
            io(fs::remove_file(b))?;
        }
        Ok(())
    }
}
