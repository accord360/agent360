//! Offline assessment and versioned recovery of application execution ledgers.
//! Callers must supply an authorized, scope-isolated store snapshot. This module
//! never dispatches a run, opens a connection, or returns private payloads.
use crate::{DeliveryOutcome, DeliveryRecord, Error, GraphRun, Result, RunStatus, StateStore};
use std::collections::BTreeMap;
mod notifications;
mod port;
pub use notifications::restore_notification_batches;
pub use port::{PortReport, port_execution, verify_backup};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ReleaseCounts {
    pub runs: usize,
    pub unfinished: usize,
    pub pending_approvals: usize,
    pub attempts: usize,
    pub pending_children: usize,
    pub positional: usize,
    pub receipts: usize,
    pub unresolved_deliveries: usize,
}

/// Only known release names from the caller's verified manifest can appear here.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ExecutionAudit {
    pub releases: BTreeMap<String, ReleaseCounts>,
    pub unclassified: usize,
}

impl ExecutionAudit {
    /// A negative result is not proof of safe deletion. Other consumers and the
    /// active release, source and backup inventory need independent checks.
    pub fn blocks_retirement(&self) -> bool {
        self.unclassified != 0
            || self.releases.values().any(|c| {
                c.unfinished + c.pending_approvals + c.pending_children + c.unresolved_deliveries
                    != 0
            })
    }
}

/// Inspect only the specified application's workflow and delivery journals.
/// Require exact (release, workflow, graph version) matches, including for
/// historical workflows which are no longer visible to new callers.
pub fn audit_execution(
    store: &dyn StateStore,
    application: &str,
    expected: &[(&str, &str, &str)],
) -> Result<ExecutionAudit> {
    if application.trim().is_empty()
        || expected.is_empty()
        || expected
            .iter()
            .any(|(r, w, v)| [r, w, v].iter().any(|s| s.trim().is_empty()))
    {
        return Err(Error(
            "application scope and release manifest required".into(),
        ));
    }
    let mut audit = ExecutionAudit::default();
    let mut owners = BTreeMap::new();
    for (key, row) in store.list(&format!("execution:{application}"))? {
        let Ok(run) = serde_json::from_value::<GraphRun>(row.value) else {
            audit.unclassified += 1;
            continue;
        };
        if run.schema_version != 1
            || run.id != key
            || run.context.application != application
            || run
                .context
                .release_pin
                .as_ref()
                .is_some_and(|p| p.application != application)
            || !expected.contains(&(
                run.release.as_str(),
                run.workflow.as_str(),
                run.version.as_str(),
            ))
        {
            audit.unclassified += 1;
            continue;
        }
        let counts = audit.releases.entry(run.release.clone()).or_default();
        owners.insert(key, run.release);
        counts.runs += 1;
        counts.positional += usize::from(run.plan.is_none());
        counts.unfinished += usize::from(!matches!(
            run.status,
            RunStatus::Succeeded | RunStatus::Failed | RunStatus::Cancelled
        ));
        for step in run.steps.values() {
            counts.attempts += step.attempts;
            counts.pending_approvals +=
                usize::from(step.approval.as_ref().is_some_and(|a| a.decision.is_none()));
            counts.pending_children +=
                step.pending_children.len() + usize::from(step.pending_child.is_some());
        }
    }
    for (key, row) in store.list(&format!("delivery:{application}"))? {
        let (Ok((id, step, sink)), Ok(delivery)) = (
            serde_json::from_str::<(String, String, String)>(&key),
            serde_json::from_value::<DeliveryRecord>(row.value),
        ) else {
            audit.unclassified += 1;
            continue;
        };
        let Some(counts) = owners
            .get(&id)
            .and_then(|release| audit.releases.get_mut(release))
        else {
            audit.unclassified += 1;
            continue;
        };
        if delivery.request.idempotency_key != key || step.is_empty() || sink.is_empty() {
            audit.unclassified += 1;
            continue;
        }
        match delivery.outcome {
            Some(DeliveryOutcome::Delivered { receipt }) if !receipt.id.trim().is_empty() => {
                counts.receipts += 1
            }
            Some(DeliveryOutcome::Rejected { .. }) => (),
            _ => counts.unresolved_deliveries += 1,
        }
    }
    Ok(audit)
}
