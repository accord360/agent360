//! Additive checkpoint upgrades in a frozen workspace. Never repoint a graph.
use super::{ExecutionAudit, audit_execution};
use crate::{DeliveryOutcome, DeliveryRecord, Error, GraphRun, Result, StateStore};
use agent360_core::VersionedState;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
pub struct PortReport {
    pub audit: ExecutionAudit,
    pub checked: usize,
    pub written: usize,
    pub remaining: usize,
}

type Rows = BTreeMap<(String, String), VersionedState>;
fn snapshot(store: &dyn StateStore, app: &str) -> Result<Rows> {
    let mut rows = Rows::new();
    for prefix in [
        "execution",
        "delivery",
        "event_delivery",
        "fanout",
        "fanout_retry",
    ] {
        let events = prefix == "event_delivery";
        let scope = if events {
            prefix.to_owned()
        } else {
            format!("{prefix}:{app}")
        };
        for (key, row) in store.list(&scope)? {
            if events {
                let parts: [String; 7] = serde_json::from_str(&key)
                    .map_err(|_| Error("unclassified event key".into()))?;
                if parts[0] != app {
                    continue;
                }
            }
            if row.revision == 0 || rows.insert((scope.clone(), key), row).is_some() {
                return Err(Error("ambiguous checkpoint revision".into()));
            }
        }
    }
    Ok(rows)
}

// Accept serde defaults, never removal of unknown fields or changed scalars.
fn preserves(old: &Value, new: &Value) -> bool {
    match (old, new) {
        (Value::Object(a), Value::Object(b)) => a
            .iter()
            .all(|(k, v)| b.get(k).is_some_and(|w| preserves(v, w))),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(v, w)| preserves(v, w))
        }
        _ => old == new,
    }
}
fn invalid() -> Error {
    Error("unverified checkpoint, receipt or backup revision".into())
}

/// Read-only dry run against an independently restored backup. Use two
/// quiesced stores scoped by the operator to one authorized workspace.
pub fn verify_backup(
    store: &dyn StateStore,
    backup: &dyn StateStore,
    app: &str,
    manifest: &[(&str, &str, &str)],
) -> Result<PortReport> {
    port_execution(store, backup, app, manifest, 0)
}

/// Each compare-and-swap checkpoints one additive conversion. Repeat with
/// the SAME immutable backup until verification reports zero remaining.
/// This does not invoke any run or transport.
pub fn port_execution(
    store: &dyn StateStore,
    backup: &dyn StateStore,
    app: &str,
    manifest: &[(&str, &str, &str)],
    limit: usize,
) -> Result<PortReport> {
    if std::ptr::addr_eq(store, backup) {
        return Err(Error("independent restored backup required".into()));
    }
    let audit = audit_execution(backup, app, manifest)?;
    if audit.unclassified != 0 || audit_execution(store, app, manifest)? != audit {
        return Err(Error(
            "unclassified release, receipt or divergent execution counts".into(),
        ));
    }
    let original = snapshot(backup, app)?;
    let actual = snapshot(store, app)?;
    if !original.keys().eq(actual.keys()) {
        return Err(Error("backup key mismatch".into()));
    }
    let mut runs = BTreeMap::new();
    for ((scope, id), row) in &original {
        if scope.starts_with("execution:") {
            let r: GraphRun = serde_json::from_value(row.value.clone()).map_err(|_| invalid())?;
            if r.schema_version != 1
                || r.context.application != app
                || &r.id != id
                || !manifest.contains(&(
                    r.release.as_str(),
                    r.workflow.as_str(),
                    r.version.as_str(),
                ))
            {
                return Err(invalid());
            }
            runs.insert(id.clone(), r);
        }
    }
    let mut pending = Vec::new();
    for (address, row) in &original {
        let (scope, key) = address;
        let value = row.value.clone();
        let canonical = match scope.split(':').next() {
            Some("execution") => serde_json::to_value(&runs[key]).map_err(|_| invalid())?,
            Some("event_delivery") => {
                let run = value
                    .get("run_id")
                    .and_then(Value::as_str)
                    .and_then(|id| runs.get(id))
                    .ok_or_else(invalid)?;
                crate::upgrade_event(key, value, run)?
            }
            Some("delivery") => {
                let receipt: DeliveryRecord =
                    serde_json::from_value(value).map_err(|_| invalid())?;
                if matches!(
                    receipt.outcome,
                    None | Some(DeliveryOutcome::Uncertain { .. })
                ) || matches!(&receipt.outcome,Some(DeliveryOutcome::Delivered{receipt}) if receipt.id.trim().is_empty())
                {
                    return Err(Error(
                        "reconcile uncertain delivery before migration".into(),
                    ));
                }
                serde_json::to_value(receipt).map_err(|_| invalid())?
            }
            Some("fanout" | "fanout_retry") => crate::upgrade_fanout(
                key,
                value,
                scope.starts_with("fanout_retry:"),
                &runs,
                manifest,
            )?,
            _ => return Err(invalid()),
        };
        let live = &actual[address];
        if !preserves(&row.value, &canonical) {
            return Err(Error("non-additive checkpoint conversion blocked".into()));
        }
        if live.value == row.value && live.revision == row.revision {
            if canonical != row.value {
                pending.push((address, row.revision, canonical));
            }
        } else if canonical == row.value
            || live.value != canonical
            || Some(live.revision) != row.revision.checked_add(1)
        {
            return Err(invalid());
        }
    }
    let written = limit.min(pending.len());
    let remaining = pending.len() - written;
    for ((scope, key), revision, value) in pending.into_iter().take(limit) {
        let next = revision.checked_add(1).ok_or_else(invalid)?;
        if store.compare_exchange(scope, key, Some(revision), value)? != next {
            return Err(invalid());
        }
    }
    Ok(PortReport {
        audit,
        checked: actual.len(),
        written,
        remaining,
    })
}
