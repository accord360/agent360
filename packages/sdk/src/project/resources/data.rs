//! Two related typed records and their idempotency receipt share one atomic
//! StateStore value. Business data is never part of a project source descriptor.
use super::{TableHandle, denied, opaque_id};
use crate::workspace::digest;
use crate::{Invocation, JsonSchema, Result, StateStore, unix_time_ms};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DataAction {
    Read,
    Insert,
    Render,
    Retrieve,
    Migrate,
}

pub type DataGrant = Arc<dyn Fn(DataAction, &Invocation) -> bool + Send + Sync>;

#[derive(Clone)]
pub struct ProjectData {
    rows: Arc<dyn StateStore>,
    artifacts: Arc<dyn StateStore>,
    application: String,
    authorize: DataGrant,
    retention_ms: u64,
}
pub struct StoredArtifact {
    pub reference: String,
    pub json: String,
}
/// Explicit, compatible schema transitions retain prior definitions for pinned
/// clients. A destructive change requires a separate migration.
pub struct SchemaReview<'a> {
    pub previous: Option<&'a str>,
    pub migration: &'a str,
    pub recovery: &'a str,
}
pub struct TablePair<P, C> {
    data: ProjectData,
    parent: TableHandle<P>,
    child: TableHandle<C>,
    pair: String,
    schema: String,
}
pub trait Related<P> {
    fn references(&self, parent: &P, operation: &str) -> bool;
}
// The operation key is independent of the release. Never reinterpret a pending
// job under a different set of table, workspace or sandbox contracts.
fn resource_contract(ctx: &Invocation) -> Result<Value> {
    if ctx.release_pin.is_none() {
        return Ok(Value::Null);
    }
    let resources = &ctx.release_graph.as_ref().ok_or_else(denied)?["resources"];
    if resources.as_object().is_none_or(|v| v.is_empty()) {
        return Err(denied());
    }
    Ok(Value::String(crate::git::digest(resources)?))
}
impl ProjectData {
    /// Adapters must already be scoped by the launcher. Also bind the exact
    /// application identity from the execution context for every operation.
    pub fn new(
        rows: Arc<dyn StateStore>,
        artifacts: Arc<dyn StateStore>,
        application: &str,
        retention_ms: u64,
        authorize: DataGrant,
    ) -> Result<Self> {
        if application.is_empty() || !(1..=31_536_000_000).contains(&retention_ms) {
            return Err(denied());
        }
        Ok(Self {
            rows,
            artifacts,
            application: application.into(),
            retention_ms,
            authorize,
        })
    }
    pub fn check(&self, action: DataAction, ctx: &Invocation) -> Result<()> {
        ctx.check_control()?;
        if ctx.application != self.application
            || ctx.caller.trim().is_empty()
            || !(self.authorize)(action, ctx)
        {
            return Err(denied());
        }
        Ok(())
    }
    pub fn bind<P: JsonSchema, C: JsonSchema + Related<P>>(
        &self,
        parent: TableHandle<P>,
        child: TableHandle<C>,
    ) -> Result<TablePair<P, C>> {
        let matches_application = self.application == parent.project
            || self
                .application
                .strip_prefix("agent360-workspace:")
                .and_then(|encoded| serde_json::from_str::<[String; 4]>(encoded).ok())
                .is_some_and(|parts| parts[3] == parent.project);
        if !matches_application
            || parent.project != child.project
            || child.parent.as_deref() != Some(&format!("table/{}", parent.id))
        {
            return Err(denied());
        }
        let pair = json!([self.application, parent.project, parent.id, child.id]).to_string();
        let schema =
            digest(&json!([pair, schemars::schema_for!(P), schemars::schema_for!(C)]).to_string());
        Ok(TablePair {
            data: self.clone(),
            parent,
            child,
            pair,
            schema,
        })
    }
}
impl<P: Serialize + DeserializeOwned, C: Serialize + DeserializeOwned + Related<P>>
    TablePair<P, C>
{
    pub fn schema(&self) -> &str {
        &self.schema
    }
    fn versions(&self) -> Result<(Option<u64>, Vec<Value>)> {
        let Some(state) = self.data.rows.load("project-schema-v1", &self.pair)? else {
            return Ok((None, Vec::new()));
        };
        Ok((
            Some(state.revision),
            state.value.as_array().ok_or_else(denied)?.clone(),
        ))
    }
    pub fn provision(
        &self,
        ctx: &Invocation,
        review: SchemaReview<'_>,
        compatible: impl FnOnce(&str, &str) -> bool,
    ) -> Result<()> {
        self.data.check(DataAction::Migrate, ctx)?;
        let (rev, mut versions) = self.versions()?;
        let old = versions.last().and_then(|v| v["schema"].as_str());
        if old == Some(self.schema()) {
            return Ok(());
        }
        if old != review.previous
            || review.migration.trim().is_empty()
            || review.recovery.trim().is_empty()
            || versions.len() >= 128
            || old.is_some_and(|s| !compatible(s, self.schema()))
        {
            return Err(denied());
        }
        versions.push(json!({
            "schema":self.schema,"migration":digest(review.migration),
            "recovery":digest(review.recovery),"at":unix_time_ms(),"actor":digest(&ctx.caller)
        }));
        self.data.check(DataAction::Migrate, ctx)?;
        self.data
            .rows
            .compare_exchange("project-schema-v1", &self.pair, rev, json!(versions))
            .map_err(|_| denied())?;
        Ok(())
    }
    pub fn ready(&self) -> Result<()> {
        if self
            .versions()?
            .1
            .iter()
            .any(|version| version["schema"] == self.schema)
        {
            Ok(())
        } else {
            Err(denied())
        }
    }
    fn key(&self, ctx: &Invocation, op: &str) -> Result<String> {
        self.data.check(DataAction::Read, ctx)?;
        if op.is_empty()
            || op.len() > 128
            || ctx.user_id.as_deref().is_none_or(|id| id.trim().is_empty())
        {
            return Err(denied());
        }
        self.ready()?;
        Ok(digest(
            &json!([self.pair, ctx.caller, ctx.user_id, op]).to_string(),
        ))
    }
    pub fn get(&self, ctx: &Invocation, op: &str) -> Result<Option<(P, C)>> {
        let key = self.key(ctx, op)?;
        let Some(row) = self.data.rows.load("project-data-v1", &key)? else {
            return Ok(None);
        };
        let value = row.value;
        if value["identity"] != key
            || value["operation"] != op
            || value["resources"] != resource_contract(ctx)?
            || !self
                .versions()?
                .1
                .iter()
                .any(|v| v["schema"] == value["schema"])
        {
            return Err(denied());
        }
        let parent: P =
            serde_json::from_value(value["rows"][&self.parent.id].clone()).map_err(|_| denied())?;
        let child: C =
            serde_json::from_value(value["rows"][&self.child.id].clone()).map_err(|_| denied())?;
        if !child.references(&parent, op) {
            return Err(denied());
        }
        self.data.check(DataAction::Read, ctx)?;
        Ok(Some((parent, child)))
    }
    /// Build rows before the compare/exchange. A competing winner must have
    /// the exact same typed input. No partial parent is ever visible.
    pub fn insert(
        &self,
        ctx: &Invocation,
        op: &str,
        input: &impl Serialize,
        make: impl FnOnce() -> Result<(P, C)>,
    ) -> Result<(P, C)> {
        self.data.check(DataAction::Insert, ctx)?;
        let key = self.key(ctx, op)?;
        let resources = resource_contract(ctx)?;
        let hash = digest(&serde_json::to_string(input).map_err(|_| denied())?);
        if self.data.rows.load("project-data-v1", &key)?.is_none() {
            let (parent, child) = make()?;
            if !child.references(&parent, op) {
                return Err(denied());
            }
            let value = json!({
                "identity":key,"resources":resources,"schema":self.schema,"operation":op,"input_digest":hash,
                "rows":{(&self.parent.id):parent,(&self.child.id):child}
            });
            if value.to_string().len() > 131072 {
                return Err(denied());
            }
            self.data.check(DataAction::Insert, ctx)?;
            if self
                .data
                .rows
                .compare_exchange("project-data-v1", &key, None, value)
                .is_ok()
            {
                return Ok((parent, child));
            }
        }
        let row = self
            .data
            .rows
            .load("project-data-v1", &key)?
            .ok_or_else(denied)?;
        if row.value["input_digest"] != hash {
            return Err(denied());
        }
        self.get(ctx, op)?.ok_or_else(denied)
    }
    pub fn artifact(&self, ctx: &Invocation, op: &str) -> Result<Option<StoredArtifact>> {
        self.data.check(DataAction::Retrieve, ctx)?;
        let key = self.key(ctx, op)?;
        let Some(row) = self.data.artifacts.load("project-artifacts-v1", &key)? else {
            return Ok(None);
        };
        let v = row.value;
        if v["identity"] != key
            || v["resources"] != resource_contract(ctx)?
            || v["until"]
                .as_u64()
                .is_none_or(|until| until <= unix_time_ms())
        {
            return Err(denied());
        }
        self.data.check(DataAction::Retrieve, ctx)?;
        Ok(Some(StoredArtifact {
            reference: v["id"].as_str().ok_or_else(denied)?.into(),
            json: v["report"].as_str().ok_or_else(denied)?.into(),
        }))
    }
    pub fn render(
        &self,
        ctx: &Invocation,
        op: &str,
        job: impl FnOnce(&P, &C) -> Result<String>,
    ) -> Result<StoredArtifact> {
        self.data.check(DataAction::Render, ctx)?;
        let key = self.key(ctx, op)?;
        let (parent, child) = self.get(ctx, op)?.ok_or_else(denied)?;
        if let Some(saved) = self.artifact(ctx, op)? {
            return Ok(saved);
        }
        let output = job(&parent, &child)?;
        if output.len() > 65536 || serde_json::from_str::<Value>(&output).is_err() {
            return Err(denied());
        }
        let receipt = json!({"id":opaque_id(),"identity":key,"resources":resource_contract(ctx)?,"report":output,"until":unix_time_ms()+self.data.retention_ms});
        self.data.check(DataAction::Render, ctx)?;
        // Reconcile the durable winner even when the acknowledgement was lost.
        let _ack =
            self.data
                .artifacts
                .compare_exchange("project-artifacts-v1", &key, None, receipt);
        self.artifact(ctx, op)?.ok_or_else(denied)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemoryRunStore;
    use serde::Deserialize;
    use std::marker::PhantomData;
    #[derive(Serialize, Deserialize, JsonSchema)]
    struct Parent {
        id: String,
    }
    #[derive(Serialize, Deserialize, JsonSchema)]
    struct Child {
        parent: String,
        operation: String,
    }
    impl Related<Parent> for Child {
        fn references(&self, parent: &Parent, operation: &str) -> bool {
            self.parent == parent.id && self.operation == operation
        }
    }
    fn make(
        project: &str,
        db: &Arc<MemoryRunStore>,
        grant: DataGrant,
    ) -> Result<TablePair<Parent, Child>> {
        let data = ProjectData::new(db.clone(), db.clone(), project, 100, grant)?;
        data.bind(
            TableHandle {
                project: project.into(),
                parent: None,
                id: "parents".into(),
                row: PhantomData,
            },
            TableHandle {
                project: project.into(),
                parent: Some("table/parents".into()),
                id: "children".into(),
                row: PhantomData,
            },
        )
    }
    fn context(project: &str) -> Invocation {
        Invocation {
            application: project.into(),
            caller: "owner".into(),
            user_id: Some("user".into()),
            ..Default::default()
        }
    }
    fn initialize(pair: &TablePair<Parent, Child>, ctx: &Invocation) -> Result<()> {
        pair.provision(
            ctx,
            SchemaReview {
                previous: None,
                migration: "initialize",
                recovery: "preserve",
            },
            |_, _| false,
        )
    }
    #[test]
    fn scoped_atomic_rows_and_compatible_schema_reviews() -> Result<()> {
        let db = Arc::new(MemoryRunStore::default());
        let pair = make("gtm", &db, Arc::new(|_, _| true))?;
        let read = make("gtm", &db, Arc::new(|a, _| a == DataAction::Read))?;
        let ctx = context("gtm");
        assert!(pair.ready().is_err());
        assert!(initialize(&read, &ctx).is_err());
        initialize(&pair, &ctx)?;
        let mut changed = make("gtm", &db, Arc::new(|_, _| true))?;
        changed.schema = "new-version".into();
        let review = || SchemaReview {
            previous: Some(pair.schema()),
            migration: "migration",
            recovery: "recovery",
        };
        assert!(changed.provision(&ctx, review(), |_, _| false).is_err());
        assert!(changed.ready().is_err());
        assert!(read.insert(&ctx, "op", &1, || panic!()).is_err());
        let record = |id: &str| {
            (
                Parent { id: id.into() },
                Child {
                    parent: id.into(),
                    operation: "op".into(),
                },
            )
        };
        assert!(
            pair.insert(&ctx, "op", &1, || {
                let (_parent, _) = record("id");
                Err(denied())
            })
            .is_err()
        );
        assert!(
            pair.insert(&ctx, "op", &1, || Ok((record("id").0, record("foreign").1)))
                .is_err()
        );
        assert!(pair.get(&ctx, "op")?.is_none());
        let barrier = std::sync::Barrier::new(4);
        let winners = std::thread::scope(|s| {
            (0..4)
                .map(|i| {
                    let op = &pair;
                    let context = &ctx;
                    let sync = &barrier;
                    s.spawn(move || {
                        sync.wait();
                        op.insert(context, "op", &1, || Ok(record(&format!("id{i}"))))
                            .unwrap()
                            .0
                            .id
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .map(|t| t.join().unwrap())
                .collect::<Vec<_>>()
        });
        assert!(winners.iter().all(|id| id == &winners[0]));
        assert_eq!(db.list("project-data-v1")?.len(), 1);
        assert!(pair.insert(&ctx, "op", &2, || panic!()).is_err());
        changed.provision(&ctx, review(), |_, _| true)?;
        assert_eq!(read.get(&ctx, "op")?.unwrap().0.id, winners[0]);
        let other = make("coding", &db, Arc::new(|_, _| true))?;
        initialize(&other, &context("coding"))?;
        assert!(other.get(&ctx, "op").is_err());
        assert!(other.get(&context("coding"), "op")?.is_none());
        assert!(read.render(&ctx, "op", |_, _| panic!()).is_err());
        pair.render(&ctx, "op", |_, _| Ok("{}".into()))?;
        assert!(read.artifact(&ctx, "op").is_err());
        assert!(other.artifact(&context("coding"), "op")?.is_none());
        std::thread::sleep(std::time::Duration::from_millis(110));
        assert!(pair.artifact(&ctx, "op").is_err());
        assert!(pair.render(&ctx, "op", |_, _| panic!()).is_err());
        Ok(())
    }
}
