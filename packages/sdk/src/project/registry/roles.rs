//! A placement can tighten its target's permissions, never relax them.
use super::super::extensions::Extensions;
use super::*;
use std::collections::BTreeSet;

pub(super) fn validate(entries: &BTreeMap<String, Declaration>, ext: &Extensions) -> Result<()> {
    // Resolve aliases before evaluating effects. Follow only declared callable
    // edges, never incoming channel routes or arbitrary user callbacks.
    let lookup = |id: &str| -> Option<&dyn Tool> {
        if let Some(k) = id.strip_prefix("step-definition/") {
            return ext.steps.get(k).map(AsRef::as_ref);
        }
        if let Some(k) = id.strip_prefix("function/") {
            return ext.functions.get(k).map(AsRef::as_ref);
        }
        match &entries.get(&format!("tool/{id}"))?.value {
            Definition::Tool(t) => Some(t.as_ref()),
            _ => None,
        }
    };
    let resolve = |start: &str, owner: Option<&str>| -> Result<(Effect, bool)> {
        let mut id = start.to_owned();
        let mut seen = BTreeSet::new();
        let mut required = Effect::Pure;
        let mut review = false;
        loop {
            if !seen.insert(id.clone()) || seen.len() > 32 {
                return Err(Error(format!("recursive or excessive tool alias: {start}")));
            }
            if let Some(agent) = ext.owners.get(&id)
                && (owner != Some(agent.as_str()) || seen.len() != 1)
            {
                return Err(Error(format!("binding {id} belongs to agent/{agent}")));
            }
            let Some(tool) = lookup(&id) else {
                return Err(Error(format!("unselected callable {id}")));
            };
            required = required.max(tool.minimum_effect().unwrap_or(Effect::Pure));
            review |= tool.requires_approval();
            if tool.binding().is_none() {
                break;
            }
            match tool.references().as_slice() {
                [ComponentCall::Tool { key }] => id = key.clone(),
                [ComponentCall::Workflow { key }] => {
                    let Definition::Workflow(g) = &entries
                        .get(&format!("workflow/{key}"))
                        .ok_or_else(|| Error(format!("unselected workflow/{key}")))?
                        .value
                    else {
                        return Err(Error("expected a workflow".into()));
                    };
                    // The child still performs its own approvals.
                    for node in g.nodes.values() {
                        required = required.max(node.effect);
                    }
                    break;
                }
                [_] => {
                    required = Effect::Reconcile;
                    break;
                }
                _ => return Err(Error(format!("ambiguous tool target {id}"))),
            }
        }
        Ok((required, review))
    };
    for (key, record) in entries {
        match &record.value {
            Definition::Tool(t) if t.binding().is_some() => {
                let name = key.trim_start_matches("tool/");
                if resolve(name, ext.owners.get(name).map(String::as_str))?.1 {
                    return Err(Error(format!(
                        "{key}: cannot re-export a protected operation"
                    )));
                }
            }
            Definition::Workflow(g) => {
                for node in g.nodes.values() {
                    let shared = shared_step(node)
                        .filter(|id| ext.steps.contains_key(*id))
                        .map(|id| ComponentCall::Tool {
                            key: format!("step-definition/{id}"),
                        });
                    for target in node.task.references().into_iter().chain(shared) {
                        if matches!(
                            target,
                            ComponentCall::Agent { .. }
                                | ComponentCall::Model { .. }
                                | ComponentCall::Delegate { .. }
                        ) && node.effect != Effect::Reconcile
                        {
                            return Err(Error(format!(
                                "{key}/{}: model calls require reconciliation",
                                node.id
                            )));
                        }
                        if let ComponentCall::Tool { key: id } = target {
                            let (minimum, approved) = resolve(&id, None)?;
                            if node.effect < minimum
                                || (approved
                                    && node.reviewer.as_ref().is_none_or(|v| v.trim().is_empty()))
                            {
                                return Err(Error(format!(
                                    "{key}/{} weakens the effect or approval required by {id}",
                                    node.id
                                )));
                            }
                        }
                    }
                }
            }
            Definition::Agent(a) => {
                for name in &a.tools {
                    let (_, approval) = resolve(name, Some(&a.id))?;
                    let tools = &a.policy.execution.tools;
                    if !tools.allows(name) || (approval && !tools.requires_approval(name)) {
                        return Err(Error(format!(
                            "{key}: missing permission or approval for {name}"
                        )));
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}
