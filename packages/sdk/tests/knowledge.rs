use agent360_sdk::{MemoryRunStore, Result, knowledge::*, unix_time_ms};
use std::cell::Cell;
#[test]
fn deleted_and_edited_facts_invalidate_derivatives() -> Result<()> {
    let db = MemoryRunStore::default();
    let k = Knowledge::new(&db, "tenant", "resource", "v1", 2, &|_, _, _| true)?;
    let other = Knowledge::new(&db, "tenant", "other", "v1", 2, &|_, _, _| true)?;
    let expiry = unix_time_ms() + 5000;
    let rev = k.write("one", "company", "Example", expiry, None)?;
    assert!(k.write("one", "company", "stale", expiry, None).is_err());
    assert!(other.recall("one", 100)?.inputs.is_empty());
    let plan = k.recall("one", 100)?;
    k.write("one", "company", "Updated", expiry, Some(rev))?;
    assert!(k.compact(plan, "Stale").is_err());
    k.derive("one", "two", "company")?;
    k.compact(k.recall("two", 100)?, "summary")?;
    assert_eq!(k.summary("two")?.as_deref(), Some("summary"));
    let plan = k.recall("one", 100)?;
    k.delete("one", "company")?;
    assert!(k.compact(plan, "stale").is_err());
    assert!(k.summary("two")?.is_none());
    for t in ["one", "two"] {
        assert!(k.recall(t, 100)?.inputs.is_empty());
    }
    Ok(())
}
#[test]
fn exact_scoped_lookup_then_revoke() -> Result<()> {
    let db = MemoryRunStore::default();
    let visible = Cell::new(true);
    let grant = |a: Access, _: &str, id: &str| a == Access::Index || id == "guide" && visible.get();
    let k = Knowledge::new(&db, "t", "r", "v1", 2, &grant)?;
    let doc = |value, text: &str| Document {
        source_revision: 3,
        chunker: "paragraph-v1".into(),
        embedding_version: "v1".into(),
        chunks: vec![Chunk {
            text: text.into(),
            embedding: vec![value, 0.],
        }],
    };
    k.index("hidden", doc(0., "forbidden"))?;
    k.index("guide", doc(1., "Schedule a demo"))?;
    let hits = k.retrieve(&[0., 0.], 1, 100)?;
    let hit = &hits[0];
    assert_eq!(
        format!(
            "{} [{}@{}#{}]",
            hit.excerpt, hit.source, hit.revision, hit.chunk
        ),
        "Schedule a demo [guide@3#0]"
    );
    assert!(k.retrieve(&[0.], 1, 100).is_err());
    assert!(k.retrieve(&[0., 0.], 1, 1)?.is_empty());
    visible.set(false);
    assert!(k.retrieve(&[0., 0.], 1, 100)?.is_empty());
    Ok(())
}
