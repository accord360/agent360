//! Keep Git generations out of the mutable catalog. All inserts and the final
//! integrity read share the same transaction and per-namespace lock.
use super::*;
use agent360_core::catalog::git::{Candidate, Reference, Verified, drift};

pub(super) fn load(
    tx: &mut Transaction<'_>,
    ns: &str,
    expected: &Reference,
) -> Result<Option<Verified>> {
    let Some(row) = tx
        .query_opt(
            "SELECT b.generation,b.manifest,b.membership::text,b.evidence::text FROM agent360_git_builds b
         WHERE b.scope=$1 AND b.artifact=$2",
            &[&ns, &expected.build.artifact],
        )
        .map_err(db)?
    else {
        return Ok(None);
    };
    let generation: i64 = row.get(0);
    if row.get::<_, &str>(1) != expected.manifest
        || serde_json::from_str::<Reference>(row.get(3)).map_err(db)? != *expected
    {
        return Err(drift());
    }
    let snapshot = read(tx, ns, Some(generation))?.ok_or_else(drift)?;
    // A missing version or altered edge is drift even when its JSON copy survives.
    let valid:bool=tx.query_one(
        "SELECT (SELECT count(*) FROM jsonb_object_keys(s.revisions))=$3 AND NOT EXISTS (
            SELECT 1 FROM jsonb_each_text(s.revisions) AS r
            LEFT JOIN agent360_component_versions v ON v.scope=s.scope AND v.component=r.key AND v.revision=r.value::bigint
            WHERE v.origin IS DISTINCT FROM 'git' OR v.descriptor->'references' IS DISTINCT FROM
              (SELECT coalesce(jsonb_agg(e.target ORDER BY e.ordinal),'[]'::jsonb) FROM agent360_component_edges e
               WHERE e.scope=v.scope AND e.component=v.component AND e.revision=v.revision))
         FROM agent360_config_snapshots s WHERE s.scope=$1 AND generation=$2",
         &[&ns,&generation,&(snapshot.components.len() as i64)]).map_err(db)?.get(0);
    if !valid || snapshot.release != expected.manifest {
        return Err(drift());
    }
    Candidate {
        build: expected.build.clone(),
        membership: serde_json::from_str(row.get(2)).map_err(db)?,
        components: snapshot.components,
    }
    .verify(expected)
    .map(Some)
}

pub(super) fn insert(tx: &mut Transaction<'_>, ns: &str, verified: &Verified) -> Result<()> {
    let candidate = verified.candidate();
    let reference = candidate.reference()?;
    if load(tx, ns, &reference)?.is_some() {
        return Ok(());
    }
    for (key, d) in &candidate.components {
        tx.execute(
            "INSERT INTO agent360_components(scope,component,active_revision,baseline)
            VALUES ($1,$2,0,$3::text::jsonb) ON CONFLICT DO NOTHING",
            &[&ns, key, &serde_json::to_string(d).map_err(db)?],
        )
        .map_err(db)?;
    }
    let mut members = std::collections::BTreeMap::new();
    for (key, d) in &candidate.components {
        let existing=tx.query_opt("SELECT revision FROM agent360_component_versions
            WHERE scope=$1 AND component=$2 AND origin='git' AND descriptor=$3::text::jsonb ORDER BY revision DESC LIMIT 1",
            &[&ns,key,&serde_json::to_string(d).map_err(db)?]).map_err(db)?;
        let revision = match existing {
            Some(row) => row.get(0),
            None => version(tx, ns, d, &reference.manifest, "git")?,
        };
        members.insert(key, revision);
    }
    let generation:i64=tx.query_one("INSERT INTO agent360_config_snapshots(scope,generation,release,revisions)
            SELECT $1,coalesce(max(generation),0)+1,$2,$3::text::jsonb FROM agent360_config_snapshots WHERE scope=$1 RETURNING generation",
            &[&ns,&reference.manifest,&serde_json::to_string(&members).map_err(db)?]).map_err(db)?.get(0);
    tx.execute(
        "INSERT INTO agent360_git_builds(scope,artifact,manifest,membership,generation,evidence)
       VALUES ($1,$2,$3,$4::text::jsonb,$5,$6::text::jsonb)",
        &[
            &ns,
            &reference.build.artifact,
            &reference.manifest,
            &serde_json::to_string(&candidate.membership).map_err(db)?,
            &generation,
            &serde_json::to_string(&reference).map_err(db)?,
        ],
    )
    .map_err(db)?;
    load(tx, ns, &reference)?.ok_or_else(drift)?;
    Ok(())
}

/// Never overwrite a historical descriptor shared with another snapshot.
/// Append fresh versions and reconnect only this verified snapshot.
pub(super) fn repair(tx: &mut Transaction<'_>, ns: &str, verified: &Verified) -> Result<()> {
    let candidate = verified.candidate();
    let r = candidate.reference()?;
    if let Some(row)=tx.query_opt("SELECT generation FROM agent360_git_builds WHERE scope=$1 AND artifact=$2 AND manifest=$3",&[&ns,&r.build.artifact,&r.manifest]).map_err(db)? {
        let generation:i64=row.get(0);
        tx.execute("DELETE FROM agent360_git_builds WHERE scope=$1 AND artifact=$2",&[&ns,&r.build.artifact]).map_err(db)?;
        tx.execute("DELETE FROM agent360_config_snapshots WHERE scope=$1 AND generation=$2",&[&ns,&generation]).map_err(db)?;
        for descriptor in candidate.components.values(){
            version(tx,ns,descriptor,&r.manifest,"git")?;
        }
    }
    insert(tx, ns, verified)
}
