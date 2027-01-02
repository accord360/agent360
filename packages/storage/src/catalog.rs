use crate::PostgresStore;
use agent360_core::{Error, Result, catalog::*};
use postgres::{GenericClient, Transaction};
use serde_json::{Value, json};

fn db(_: impl std::fmt::Display) -> Error {
    Error("component catalog unavailable".into())
}
fn stale() -> Error {
    Error("catalog generation conflict".into())
}
fn missing() -> Error {
    Error("catalog resource not found".into())
}

impl PostgresStore {
    fn legacy_transaction<T>(
        &self,
        scope: &str,
        f: impl FnOnce(&mut Transaction<'_>) -> Result<T>,
    ) -> Result<T> {
        if scope.starts_with("git:v1:") {
            return Err(stale());
        }
        self.transaction(scope, |tx| {
            if linked(tx, scope)? {
                return Err(Error("linked settings require Git review".into()));
            }
            f(tx)
        })
    }
    fn transaction<T>(
        &self,
        scope: &str,
        f: impl FnOnce(&mut Transaction<'_>) -> Result<T>,
    ) -> Result<T> {
        let mut connection = self.client.lock().map_err(db)?;
        let mut tx = connection.transaction().map_err(db)?;
        tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1,360))",
            &[&scope],
        )
        .map_err(db)?;
        let value = f(&mut tx)?;
        tx.commit().map_err(db)?;
        Ok(value)
    }
}

fn read(
    client: &mut impl GenericClient,
    scope: &str,
    generation: Option<i64>,
) -> Result<Option<Snapshot>> {
    let Some(row)=client.query_opt("SELECT generation,release,revisions::text FROM agent360_config_snapshots WHERE scope=$1 AND ($2::bigint IS NULL OR generation=$2) ORDER BY generation DESC LIMIT 1",&[&scope,&generation]).map_err(db)? else{return Ok(None)};
    let revisions: String = row.get(2);
    let mut components = Manifest::new();
    for component in client.query("SELECT v.component,v.descriptor::text FROM jsonb_each_text($2::text::jsonb) r JOIN agent360_component_versions v ON v.scope=$1 AND v.component=r.key AND v.revision=r.value::bigint",&[&scope,&revisions]).map_err(db)? {
        components.insert(component.get(0),serde_json::from_str(component.get(1)).map_err(db)?);
    }
    Ok(Some(Snapshot {
        generation: row.get(0),
        release: row.get(1),
        components,
    }))
}

fn version(
    tx: &mut Transaction<'_>,
    scope: &str,
    d: &Descriptor,
    release: &str,
    origin: &str,
) -> Result<i64> {
    let key = d.key();
    let serialized = serde_json::to_string(d).map_err(db)?;
    let rev:i64=tx.query_one("INSERT INTO agent360_component_versions(scope,component,revision,descriptor,origin,release)
        SELECT $1,$2,coalesce(max(revision),0)+1,$3::text::jsonb,$4,$5 FROM agent360_component_versions WHERE scope=$1 AND component=$2 RETURNING revision",
        &[&scope,&key,&serialized,&origin,&release]).map_err(db)?.get(0);
    for (i, target) in d.references.iter().enumerate() {
        tx.execute("INSERT INTO agent360_component_edges(scope,component,revision,ordinal,target) VALUES($1,$2,$3,$4,$5)",&[&scope,&key,&rev,&(i as i32),target]).map_err(db)?;
    }
    Ok(rev)
}

fn snapshot(
    tx: &mut Transaction<'_>,
    scope: &str,
    release: &str,
    generation: i64,
    actor: &str,
    subject: &str,
) -> Result<Snapshot> {
    tx.execute("INSERT INTO agent360_config_snapshots(scope,generation,release,revisions) SELECT $1,$2,$3,coalesce(jsonb_object_agg(component,active_revision),'{}'::jsonb) FROM agent360_components WHERE scope=$1 AND NOT retired",&[&scope,&generation,&release]).map_err(db)?;
    let action = if subject.is_empty() {
        "reconcile"
    } else {
        "publish"
    };
    tx.execute("INSERT INTO agent360_config_audit(scope,generation,action,actor,subject) VALUES ($1,$2,$3,$4,$5)",&[&scope,&generation,&action,&actor,&subject]).map_err(db)?;
    read(tx, scope, Some(generation))?.ok_or_else(missing)
}

mod index;
fn linked(tx: &mut Transaction<'_>, scope: &str) -> Result<bool> {
    Ok(tx
        .query_opt(
            "SELECT 1 FROM agent360_git_authority WHERE scope=$1",
            &[&scope],
        )
        .map_err(db)?
        .is_some())
}

fn legacy(tx: &mut Transaction<'_>, scope: &str) -> Result<LegacyCatalog> {
    let active = read(tx, scope, None)?;
    let drafts = tx
        .query(
            "SELECT id,base,component,config::text,actor FROM agent360_config_drafts d
        WHERE d.scope=$1 AND NOT EXISTS (SELECT 1 FROM agent360_config_audit a
        WHERE a.scope=d.scope AND a.action='publish' AND a.generation=d.base+1
          AND d.id=ANY(string_to_array(a.subject,','))) ORDER BY id",
            &[&scope],
        )
        .map_err(db)?
        .into_iter()
        .map(|r| {
            Ok(Draft {
                id: r.get(0),
                base: r.get(1),
                key: r.get(2),
                config: serde_json::from_str(r.get(3)).map_err(db)?,
                actor: r.get(4),
            })
        })
        .collect::<Result<_>>()?;
    Ok(LegacyCatalog { active, drafts })
}

impl CatalogStore for PostgresStore {
    fn publications(
        &self,
        scope: &str,
        generations: &[i64],
        viewer: &str,
    ) -> Result<std::collections::BTreeMap<i64, PublicationInfo>> {
        let rows=self.client.lock().map_err(db)?.query(
            "SELECT generation, (EXTRACT(EPOCH FROM min(created_at))*1000)::bigint, bool_and(actor=$3)
             FROM agent360_config_audit
             WHERE scope=$1 AND generation=ANY($2) AND action='publish'
             GROUP BY generation HAVING count(*)=1",
            &[&scope,&generations,&viewer],
        ).map_err(db)?;
        Ok(rows
            .into_iter()
            .map(|row| {
                (
                    row.get(0),
                    PublicationInfo {
                        published_ms: row.get(1),
                        by_viewer: row.get(2),
                    },
                )
            })
            .collect())
    }

    fn legacy_drift(&self, scope: &str) -> Result<bool> {
        self.transaction(scope, |tx| {
            let Some(row) = tx
                .query_opt(
                    "SELECT frozen_digest FROM agent360_git_authority WHERE scope=$1",
                    &[&scope],
                )
                .map_err(db)?
            else {
                return Ok(false);
            };
            Ok(row.get::<_, String>(0) != git::digest(&read(tx, scope, None)?)?)
        })
    }
    fn git_authority(&self, scope: &str) -> Result<bool> {
        self.transaction(scope, |tx| linked(tx, scope))
    }
    fn legacy_catalog(&self, scope: &str) -> Result<LegacyCatalog> {
        self.legacy_transaction(scope, |tx| legacy(tx, scope))
    }
    fn cutover(&self, op: Cutover<'_>) -> Result<()> {
        self.legacy_transaction(op.scope, |tx| {
            if legacy(tx, op.scope)? != *op.baseline {
                return Err(stale());
            }
            let key = op.ledger_key;
            let value = op.ledger.to_string();
            let state_id = json!([REVIEWED_DEPLOYMENTS, key]).to_string();
            let changed = match op.expected {
                None => tx.execute(
                    "INSERT INTO agent360_state(scope,key,revision,value,state_id)
                    VALUES($1,$2,1,$3,$4) ON CONFLICT DO NOTHING",
                    &[&REVIEWED_DEPLOYMENTS, &key, &value, &state_id],
                ),
                Some(v) => tx.execute(
                    "UPDATE agent360_state SET revision=revision+1,value=$3
                    WHERE scope=$1 AND key=$2 AND revision=$4",
                    &[
                        &REVIEWED_DEPLOYMENTS,
                        &key,
                        &value,
                        &i64::try_from(v).map_err(db)?,
                    ],
                ),
            }
            .map_err(db)?;
            if changed != 1 {
                return Err(stale());
            }
            tx.execute(
                "INSERT INTO agent360_git_authority(scope,ledger_key,frozen_digest) VALUES ($1,$2,$3)",
                &[&op.scope, &key,&git::digest(&op.baseline.active)?],
            )
            .map_err(db)?;
            Ok(())
        })
    }
    fn reindex_git(&self, scope: &str, verified: &git::Verified) -> Result<()> {
        let reference = verified.candidate().reference()?;
        let ns = reference.build.namespace(scope)?;
        self.transaction(&ns, |tx| index::repair(tx, &ns, verified))
    }
    fn index_git(&self, scope: &str, candidate: &git::Verified) -> Result<()> {
        let ns = candidate.candidate().build.namespace(scope)?;
        self.transaction(&ns, |tx| index::insert(tx, &ns, candidate))
    }
    fn read_git(&self, scope: &str, release: &git::Reference) -> Result<git::Verified> {
        let ns = release.build.namespace(scope)?;
        self.transaction(&ns, |tx| {
            index::load(tx, &ns, release)?.ok_or_else(git::drift)
        })
    }
    fn reconcile(&self, scope: &str, release: &str, definitions: &Manifest) -> Result<Snapshot> {
        self.legacy_transaction(scope,|tx|{
            let old=read(tx,scope,None)?;
            let mut changed=old.as_ref().is_none_or(|s|s.release!=release);
            let keys:Vec<_>=definitions.keys().cloned().collect();
            changed |= tx.execute("UPDATE agent360_components SET retired=true WHERE scope=$1 AND NOT retired AND NOT(component=ANY($2))",&[&scope,&keys]).map_err(db)?>0;
            for (key,d) in definitions {
                if d.key()!=*key || d.references.iter().any(|r| !definitions.contains_key(r)) {return Err(Error(format!("invalid catalog reference for {key}")))}
                tx.execute("INSERT INTO agent360_components(scope,component,active_revision,baseline) VALUES ($1,$2,0,$3::text::jsonb) ON CONFLICT DO NOTHING",&[&scope,key,&serde_json::to_string(d).map_err(db)?]).map_err(db)?;
            }
            for (key,d) in definitions{
                let row=tx.query_one("SELECT active_revision,baseline::text,retired,EXISTS(SELECT 1 FROM agent360_component_versions WHERE scope=$1 AND component=$2 AND revision=active_revision AND origin='published') FROM agent360_components WHERE scope=$1 AND component=$2",&[&scope,key]).map_err(db)?;
                if row.get::<_,bool>(2){return Err(Error(format!("retired component requires reconciliation: {key}")))}
                let current:i64=row.get(0);
                let baseline:Descriptor=serde_json::from_str(row.get(1)).map_err(db)?;
                if current!=0 && baseline==*d {continue}
                let active=old.as_ref().and_then(|s|s.components.get(key));
                let overridden=row.get::<_,bool>(3);
                let new_revision=if active==Some(d){current}else{
                    let revision=version(tx,scope,d,release,if overridden{"candidate"}else{"developer"})?;
                    if overridden {
                        if d.schema!=baseline.schema || d.references!=baseline.references {
                            return Err(Error(format!("incompatible published configuration for {key}")))
                        }
                        current
                    }else{revision}
                };
                changed |= current!=new_revision;
                tx.execute("UPDATE agent360_components SET baseline=$3::text::jsonb,active_revision=$4 WHERE scope=$1 AND component=$2",&[&scope,key,&serde_json::to_string(d).map_err(db)?,&new_revision]).map_err(db)?;
            }
            if !changed {return old.ok_or_else(missing)}
            snapshot(tx,scope,release,old.map_or(1,|s|s.generation+1),"developer","")
        })
    }

    fn snapshot(&self, scope: &str, generation: Option<i64>) -> Result<Option<Snapshot>> {
        read(&mut *self.client.lock().map_err(db)?, scope, generation)
    }
    fn agent_history(&self, scope: &str, agent: &str) -> Result<Vec<Snapshot>> {
        // Snapshot membership excludes unapplied drafts and developer candidates.
        // Fetch each owned descriptor once, even when unchanged across many generations.
        let mut conn = self.client.lock().map_err(db)?;
        let mut versions = std::collections::BTreeMap::new();
        let mut result: Vec<Snapshot> = vec![];
        let rows = conn
            .query(
                "SELECT generation,release,revisions::text FROM agent360_config_snapshots
            WHERE scope=$1 AND revisions ? $2 ORDER BY generation",
                &[&scope, &format!("agent/{agent}")],
            )
            .map_err(db)?;
        let mut owned_keys = std::collections::BTreeSet::new();
        let mut timeline = Vec::new();
        for row in rows {
            let mut revisions: std::collections::BTreeMap<String, i64> =
                serde_json::from_str(row.get(2)).map_err(db)?;
            revisions.retain(|key, _| owned_by_agent(key, agent));
            owned_keys.extend(revisions.keys().cloned());
            timeline.push((row, revisions));
        }
        let keys: Vec<_> = owned_keys.into_iter().collect();
        for row in conn
            .query(
                "SELECT component,revision,descriptor::text FROM agent360_component_versions
            WHERE scope=$1 AND component=ANY($2)",
                &[&scope, &keys],
            )
            .map_err(db)?
        {
            let key: String = row.get(0);
            versions.insert(
                (key, row.get::<_, i64>(1)),
                serde_json::from_str::<Descriptor>(row.get(2)).map_err(db)?,
            );
        }
        for (row, revisions) in timeline {
            let mut components = Manifest::new();
            for (key, revision) in revisions {
                let d = versions.get(&(key.clone(), revision)).ok_or_else(missing)?;
                components.insert(key, d.clone());
            }
            if result.last().is_some_and(|prev| {
                prev.components.keys().eq(components.keys())
                    && components.iter().all(|(k, d)| {
                        d.config == prev.components[k].config
                            && d.references == prev.components[k].references
                    })
            }) {
                continue;
            }
            result.push(Snapshot {
                generation: row.get(0),
                release: row.get(1),
                components,
            });
        }
        result.reverse();
        Ok(result)
    }

    fn restore_agent(
        &self,
        scope: &str,
        base: i64,
        agent: &str,
        source: i64,
        actor: &str,
    ) -> Result<Snapshot> {
        self.legacy_transaction(scope,|tx|{
            let mut now=read(tx,scope,None)?.ok_or_else(missing)?;
            if now.generation!=base || source>=base {return Err(stale())}
            let old=read(tx,scope,Some(source))?.ok_or_else(missing)?;
            let mut changed=false;
            for (key,d) in &mut now.components {
                if !owned_by_agent(key,agent){continue}
                let previous=old.components.get(key).ok_or_else(missing)?;
                if previous.config==d.config {continue}
                d.config=previous.config.clone();
                let rev=version(tx,scope,d,&now.release,"published")?;
                let count=tx.execute("UPDATE agent360_components SET active_revision=$3 WHERE scope=$1 AND component=$2 AND NOT retired",&[&scope,key,&rev]).map_err(db)?;
                if count!=1{return Err(stale())}
                changed=true;
            }
            if !changed{return Err(stale())}
            snapshot(tx,scope,&now.release,base+1,actor,&format!("restore:agent/{agent}@{source}"))
        })
    }
    fn history(&self, scope: &str, key: &str) -> Result<Vec<Value>> {
        self.client.lock().map_err(db)?.query("SELECT revision,origin,release,descriptor::text FROM agent360_component_versions WHERE scope=$1 AND component=$2 ORDER BY revision DESC",&[&scope,&key]).map_err(db)?.into_iter().map(|row|{
            Ok(json!({"revision":row.get::<_,i64>(0),"origin":row.get::<_,String>(1),"release":row.get::<_,String>(2),"descriptor":serde_json::from_str::<Value>(row.get(3)).map_err(db)?}))
        }).collect()
    }
    fn save_draft(&self, scope: &str, draft: &Draft) -> Result<()> {
        self.legacy_transaction(scope,|tx|{
            let now=read(tx,scope,None)?.ok_or_else(missing)?;
            if now.generation!=draft.base{return Err(stale())}
            if !now.components.contains_key(&draft.key){return Err(missing())}
            tx.execute("INSERT INTO agent360_config_drafts(scope,id,base,component,config,actor) VALUES($1,$2,$3,$4,$5::text::jsonb,$6)",&[&scope,&draft.id,&draft.base,&draft.key,&draft.config.to_string(),&draft.actor]).map_err(db)?;
            tx.execute("INSERT INTO agent360_config_audit(scope,generation,action,actor,subject) VALUES ($1,$2,'draft',$3,$4)",&[&scope,&draft.base,&draft.actor,&draft.id]).map_err(db)?;
            Ok(())
        })
    }
    fn draft(&self, scope: &str, id: &str) -> Result<Draft> {
        let row=self.client.lock().map_err(db)?.query_opt("SELECT base,component,config::text,actor FROM agent360_config_drafts WHERE scope=$1 AND id=$2",&[&scope,&id]).map_err(db)?.ok_or_else(missing)?;
        Ok(Draft {
            id: id.into(),
            base: row.get(0),
            key: row.get(1),
            config: serde_json::from_str(row.get(2)).map_err(db)?,
            actor: row.get(3),
        })
    }
    fn publish(&self, scope: &str, draft: &Draft, actor: &str) -> Result<Snapshot> {
        self.publish_many(scope, std::slice::from_ref(draft), actor)
    }
    fn publish_many(&self, scope: &str, drafts: &[Draft], actor: &str) -> Result<Snapshot> {
        if drafts.is_empty() {
            return Err(missing());
        }
        let mut keys = std::collections::BTreeSet::new();
        for draft in drafts {
            if !keys.insert(&draft.key) || self.draft(scope, &draft.id)? != *draft {
                return Err(stale());
            }
        }
        let subject = drafts
            .iter()
            .map(|d| d.id.as_str())
            .collect::<Vec<_>>()
            .join(",");
        self.legacy_transaction(scope, |tx| {
            let mut now = read(tx, scope, None)?.ok_or_else(missing)?;
            for draft in drafts {
                if now.generation != draft.base {
                    return Err(stale());
                }
                let d = now.components.get_mut(&draft.key).ok_or_else(missing)?;
                d.config = draft.config.clone();
                let rev = version(tx, scope, d, &now.release, "published")?;
                tx.execute(
                    "UPDATE agent360_components SET active_revision=$3 WHERE scope=$1 AND component=$2",
                    &[&scope, &draft.key, &rev],
                )
                .map_err(db)?;
            }
            snapshot(tx, scope, &now.release, now.generation + 1, actor, &subject)
        })
    }
}
