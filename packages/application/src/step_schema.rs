//! A shared definition and version owns one schema pair, independent of graph placement.
use crate::{Application, Graph, Input, Node};
use agent360_core::{Error, Result, RunStore, catalog::Snapshot};
use serde_json::{Value, json};

pub(crate) fn identity(flow: &str, node: &Node) -> String {
    match node.task.definition_id() {
        Some(id) => json!(["shared", id, node.version]),
        None => json!(["local", flow, node.id, node.version]),
    }
    .to_string()
}
fn kind(name: &str) -> Option<&'static str> {
    Some(match name {
        "alloc::string::String" | "String" | "char" | "&str" => "string",
        "bool" => "boolean",
        "u8" | "u16" | "u32" | "u64" | "u128" | "usize" | "i8" | "i16" | "i32" | "i64" | "i128"
        | "isize" => "integer",
        "f32" | "f64" => "number",
        "()" => "null",
        n if n.starts_with("alloc::vec::Vec<") || n.starts_with('[') => "array",
        n if n.starts_with("alloc::collections::btree::map::BTreeMap<")
            || n.starts_with("std::collections::hash::map::HashMap<") =>
        {
            "object"
        }
        _ => return None,
    })
}
fn contracts(g: &Graph, n: &Node) -> [Vec<&'static str>; 2] {
    let (i, o) = n.task.boundary_types();
    let source = match &n.input {
        Input::Root => kind(&g.input.name),
        Input::Previous if n.id == g.start => kind(&g.input.name),
        Input::Named(_) => Some("object"),
        _ => None,
    };
    [
        [source, i.and_then(kind)].into_iter().flatten().collect(),
        [
            kind(&n.output.name),
            o.and_then(kind),
            if matches!(n.next, crate::Transition::End) {
                kind(&g.output.name)
            } else {
                None
            },
        ]
        .into_iter()
        .flatten()
        .collect(),
    ]
}
fn compile(field: &str, schema: &Value) -> Result<jsonschema::Validator> {
    crate::agent_schema::compile(field, schema)
        .map_err(|e| Error(e.0.replacen("Agent schema", "Step schema", 1)))
}
impl<S: RunStore> Application<'_, S> {
    pub fn step_schema_key(&self, id: &str) -> Option<String> {
        let [flow, node]: [String; 2] = serde_json::from_str(id).ok()?;
        let n = self.workflow(&flow).ok()?.nodes.get(&node)?;
        Some(format!("step-schema/{}", identity(&flow, n)))
    }
    pub fn step_schema_uses(&self, key: &str) -> Vec<(String, String)> {
        let mut uses = vec![];
        if let Some(id) = key.strip_prefix("step-schema/") {
            for (flow, g) in &self.workflows {
                for n in g.nodes.values() {
                    if identity(flow, n) == id {
                        uses.push((flow.clone(), n.id.clone()));
                    }
                }
            }
        }
        uses
    }
    pub(crate) fn validate_schema_edit(&self, key: &str, config: &Value) -> Result<()> {
        let uses = self.step_schema_uses(key);
        if uses.is_empty() {
            return Err(Error("catalog resource not found".into()));
        }
        for (idx, field) in ["input_schema", "output_schema"].into_iter().enumerate() {
            let schema = &config[field];
            if schema.is_null() {
                continue;
            }
            let validator = compile(field, schema)?;
            for (flow, node) in &uses {
                let g = self.workflow(flow)?;
                let n = &g.nodes[node];
                for &expected in &contracts(g, n)[idx] {
                    let compatible =
                        |v: &Value| v == expected || (expected == "integer" && v == "number");
                    if !compatible(&schema["type"])
                        && !schema["type"]
                            .as_array()
                            .is_some_and(|t| t.iter().any(compatible))
                    {
                        return Err(Error(format!(
                            "Step schema {field}: {flow} / {node} requires type {expected}"
                        )));
                    }
                }
                if let Some(values) = schema
                    .get("const")
                    .map(std::slice::from_ref)
                    .or_else(|| schema["enum"].as_array().map(Vec::as_slice))
                    && !values.iter().any(|v| {
                        validator.is_valid(v)
                            && (idx == 0 || n.output.validate(v).is_ok())
                            && n.task
                                .isolated_contracts()
                                .is_none_or(|(i, o)| [i, o][idx].validate(v).is_ok())
                    })
                {
                    return Err(Error(format!(
                        "Step schema {field}: no allowed value satisfies the contract"
                    )));
                }
            }
        }
        Ok(())
    }
    pub fn check_step(
        &self,
        s: &Snapshot,
        flow: &str,
        node: &str,
        field: &str,
        value: &Value,
    ) -> Result<()> {
        self.check_graph_step(s, self.workflow(flow)?, node, field, value)
    }
    pub(crate) fn check_graph_step(
        &self,
        s: &Snapshot,
        graph: &crate::Graph,
        node: &str,
        field: &str,
        value: &Value,
    ) -> Result<()> {
        let flow = &graph.id;
        let n = graph
            .nodes
            .get(node)
            .ok_or_else(|| Error("step not found".into()))?;
        let key = format!("step-schema/{}", identity(flow, n));
        if let Some(d) = s.components.get(&key)
            && !d.config[field].is_null()
        {
            compile(field, &d.config[field])?
                .validate(value)
                .map_err(|e| {
                    Error(format!(
                        "Step schema {field}: value violates {}",
                        e.schema_path()
                    ))
                })?;
        }
        Ok(())
    }
}
