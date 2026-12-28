//! Structural workflow boundaries. These are independent of executable nodes,
//! step budgets and the serialized plan used for resume compatibility.
use super::{Graph, Transition, VersionedPlan};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A structural SDK step. The placement ID is distinct from its library identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundaryStep {
    pub id: String,
    pub definition: String,
    pub name: String,
}

pub const START_ID: &str = "sdk.start";
pub const END_ID: &str = "sdk.end";
const START_NAME: &str = "START";
const END_NAME: &str = "END";

pub fn boundary_definitions() -> Vec<serde_json::Value> {
    [
        (START_ID, START_NAME, "Workflow input", "First step input"),
        (END_ID, END_NAME, "Terminal step result", "Workflow output"),
    ]
    .into_iter()
    .map(|(id, name, input, output)| {
        serde_json::json!({
            "id":id, "name":name, "version":"1", "origin":"sdk",
            "category":"boundary", "available":true, "audience":"Workflow",
            "input":input, "output":output, "effect":"pure", "modes":[]
        })
    })
    .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowBoundaries {
    pub start: BoundaryStep,
    pub end: BoundaryStep,
    /// The first executable step, omitted when hidden by the viewer's grants.
    pub entry: Option<String>,
    /// Reachable outer exits. Completion of a parallel branch is local to its join.
    pub exits: Vec<String>,
}

impl WorkflowBoundaries {
    fn derive<'a>(entry: &'a str, edges: BTreeMap<&'a str, Vec<&'a str>>) -> Self {
        let marker = |definition: &str, name: &str| {
            let mut id = definition.to_owned();
            while edges.contains_key(id.as_str()) {
                id.push('_');
            }
            BoundaryStep {
                id,
                definition: definition.into(),
                name: name.into(),
            }
        };
        let mut pending = vec![entry];
        let mut visited = BTreeSet::new();
        let mut exits = Vec::new();
        while let Some(id) = pending.pop() {
            if !visited.insert(id) {
                continue;
            }
            if let Some(next) = edges.get(id) {
                if next.is_empty() {
                    exits.push(id.to_owned());
                } else {
                    pending.extend(next.iter().copied());
                }
            }
        }
        exits.sort();
        Self {
            start: marker(START_ID, START_NAME),
            end: marker(END_ID, END_NAME),
            entry: Some(entry.to_owned()),
            exits,
        }
    }

    pub fn visible(mut self, allows: impl Fn(&str) -> bool) -> Self {
        self.entry = self.entry.filter(|id| allows(id));
        self.exits.retain(|id| allows(id));
        self
    }
}

impl Graph {
    /// Project the workflow's outer entry and terminal steps without executing it.
    pub fn boundaries(&self) -> WorkflowBoundaries {
        let edges = self.nodes.values().map(|node| {
            let next = match &node.next {
                Transition::End => vec![],
                Transition::Next(to) => vec![to.as_str()],
                Transition::Route { allowed, .. } => allowed.iter().map(String::as_str).collect(),
                Transition::Parallel { join, .. } => vec![join.as_str()],
                Transition::ForEach(plan) => vec![plan.join.as_str()],
            };
            (node.id.as_str(), next)
        });
        WorkflowBoundaries::derive(&self.start, edges.collect())
    }
}

impl VersionedPlan {
    /// Read the saved plan, even if the currently registered workflow has changed.
    pub fn boundaries(&self) -> Option<WorkflowBoundaries> {
        let plan = &self.0;
        if plan[0] != 1 {
            return None;
        }
        let mut edges = BTreeMap::new();
        for node in plan[7].as_array()? {
            let next = &node[4];
            let targets = match next[0].as_str()? {
                "end" => vec![],
                "next" => vec![next[1].as_str()?],
                "route" => next[1]
                    .as_array()?
                    .iter()
                    .map(|v| v.as_str())
                    .collect::<Option<_>>()?,
                "parallel" => vec![next[2].as_str()?],
                "each" => vec![next[1]["join"].as_str()?],
                _ => return None,
            };
            edges.insert(node[0].as_str()?, targets);
        }
        Some(WorkflowBoundaries::derive(plan[3].as_str()?, edges))
    }
}
