//! Project the plan actually executed. A plan contains private task metadata,
//! so only return graph structure and content-free execution evidence.
use super::{Control, Decision, GraphRun, VersionedPlan};
use serde_json::{Value, json};

impl VersionedPlan {
    fn topology(&self) -> Option<Value> {
        let plan = &self.0;
        if plan[0] != 1 {
            return None;
        }
        let mut nodes = Vec::new();
        for node in plan[7].as_array()? {
            let id = node[0].as_str()?;
            let next = &node[4];
            let mut edges = vec![];
            let mut join = None;
            let mode = match next[0].as_str()? {
                "end" => "end",
                "next" => {
                    edges.push(json!({"to":next[1].as_str()?,"label":""}));
                    "next"
                }
                "route" => {
                    if let Ok(control) = serde_json::from_value::<Control>(node[11].clone()) {
                        for (to, label) in control.edges() {
                            edges.push(json!({"to":to,"label":label}));
                        }
                    } else {
                        for to in next[1].as_array()? {
                            edges.push(json!({"to":to.as_str()?,"label":""}));
                        }
                    }
                    "route"
                }
                "parallel" => {
                    for (label, to) in next[1].as_object()? {
                        edges.push(json!({"to":to.as_str()?,"label":label}));
                    }
                    join = Some(next[2].as_str()?);
                    "parallel"
                }
                "each" => {
                    edges.push(json!({"to":next[1]["body"].as_str()?,"label":"Each item"}));
                    join = Some(next[1]["join"].as_str()?);
                    "for_each"
                }
                _ => return None,
            };
            nodes.push(json!({
                "id":id, "key":id, "targets":[], "mode":mode,
                "approval":!node[6].is_null(), "edges":edges, "join":join
            }));
        }
        Some(json!({
            "start": plan[3].as_str()?,
            "nodes": nodes,
            "boundaries": self.boundaries()?
        }))
    }
}

impl GraphRun {
    /// Preserve visits individually so loops, retries and unselected routes
    /// remain distinguishable even when multiple branches share an endpoint.
    pub fn execution_flow(&self) -> Value {
        let mut visits = vec![];
        for step in self.steps.values() {
            let mut targets = Vec::new();
            let mut edge = None;
            match &step.decision {
                Some(Decision::Next(to)) => targets.push(to),
                Some(Decision::Chosen { target, label }) => {
                    targets.push(target);
                    edge = Some(label);
                }
                Some(Decision::Parallel { branches, .. }) => targets.extend(branches.values()),
                Some(Decision::ForEach(plan)) => {
                    if step
                        .output
                        .as_ref()
                        .and_then(Value::as_array)
                        .is_some_and(Vec::is_empty)
                    {
                        targets.push(&plan.join);
                    } else {
                        targets.push(&plan.body);
                    }
                }
                _ => {}
            }
            let attempts: Vec<_> = step
                .attempt_history
                .iter()
                .map(|a| {
                    json!({
                        "span_id":a.span_id,"number":a.number, "start":a.started_unix_ms, "end":a.finished_unix_ms,
                        "outcome":a.outcome, "loops":a.agent_loops
                    })
                })
                .collect();
            visits.push(json!({
                "order":step.order,"node":step.node,"status":step.status,
                "targets":targets,"edge":edge,"attempts":attempts,
                "approval":step.approval.as_ref().map(|a| match a.decision {
                    Some(true) => "Approved",
                    Some(false) => "Denied",
                    None => "Pending",
                })
            }));
        }
        visits.sort_by_key(|visit| visit["order"].as_u64());
        // A branch can end locally while the parent still has a join to run.
        // Only a successful root walk reaches the workflow's END marker.
        let exit = self
            .steps
            .values()
            .filter(|s| {
                self.status == agent360_core::RunStatus::Succeeded
                    && matches!(&s.decision, Some(Decision::End))
            })
            .max_by_key(|s| s.order)
            .map(|s| &s.node);
        let mut graph = self.plan.as_ref().and_then(VersionedPlan::topology);
        // Custom routers may terminate by returning None instead of a target.
        if let (Some(graph), Some(exit)) = (&mut graph, exit)
            && let Some(exits) = graph["boundaries"]["exits"].as_array_mut()
            && !exits.iter().any(|id| id == exit.as_str())
        {
            exits.push(json!(exit));
        }
        json!({
            "graph":graph, "visits":visits, "status":self.status,
            "started_ms":self.started_ms, "ended_ms":self.ended_ms, "exit":exit
        })
    }
}
