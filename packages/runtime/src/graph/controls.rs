//! SDK-owned graph controls. All references are local to the registered graph.
use super::*;
use agent360_core::TaskOutcome;
use serde_json::json;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct When {
    pub predicate: String,
    pub target: String,
}
impl When {
    pub fn new(predicate: &str, target: &str) -> Self {
        Self {
            predicate: predicate.into(),
            target: target.into(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub value: Value,
    pub target: String,
}
impl Case {
    pub fn new(value: impl Into<Value>, target: &str) -> Self {
        Self {
            value: value.into(),
            target: target.into(),
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scalar {
    String,
    Boolean,
    Integer,
}
impl Scalar {
    fn accepts(self, v: &Value) -> bool {
        match self {
            Self::String => v.is_string(),
            Self::Boolean => v.is_boolean(),
            Self::Integer => v
                .as_i64()
                .is_some_and(|n| n.unsigned_abs() <= 9_007_199_254_740_991),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Control {
    Conditional {
        branches: Vec<When>,
        otherwise: String,
    },
    Switch {
        selector: String,
        scalar: Scalar,
        cases: Vec<Case>,
        default: String,
    },
    Iterator {
        collection: String,
        body: String,
        join: String,
        concurrency: usize,
        limit: usize,
    },
    Collect {
        retries: usize,
    },
}
#[derive(Clone)]
struct Builtin(Control);
fn require(ok: bool, message: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error(message.into()))
    }
}
fn pointer(s: &str) -> bool {
    (s.is_empty() || s.starts_with('/'))
        && s.len() <= 256
        && !s.chars().any(char::is_control)
        && s.split('~').skip(1).all(|s| s.starts_with(['0', '1']))
}
pub fn control(node: &Node) -> Option<&Control> {
    (node.task.as_ref() as &dyn std::any::Any)
        .downcast_ref::<Builtin>()
        .map(|b| &b.0)
}
impl Control {
    pub fn id(&self) -> &'static str {
        match self {
            Self::Conditional { .. } => "sdk.conditional",
            Self::Switch { .. } => "sdk.switch",
            Self::Iterator { .. } => "sdk.iterator",
            Self::Collect { .. } => "sdk.collect",
        }
    }
    pub fn edges(&self) -> Vec<(String, String)> {
        match self {
            Self::Conditional {
                branches,
                otherwise,
            } => branches
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    (
                        b.target.clone(),
                        if i == 0 {
                            "If".into()
                        } else {
                            format!("Else If {i}")
                        },
                    )
                })
                .chain([(otherwise.clone(), "Else".into())])
                .collect(),
            Self::Switch { cases, default, .. } => cases
                .iter()
                .map(|c| (c.target.clone(), format!("Case {}", c.value)))
                .chain([(default.clone(), "Default".into())])
                .collect(),
            Self::Iterator { body, join, .. } => vec![
                (body.clone(), "Each item".into()),
                (join.clone(), "Done".into()),
            ],
            Self::Collect { .. } => vec![],
        }
    }
    fn validate(&self) -> Result<()> {
        let edges = self.edges();
        require(
            edges.iter().all(|(s, _)| !s.trim().is_empty()) && edges.len() <= 65,
            "expected declared nonblank targets and at most 64 conditions",
        )?;
        match self {
            Self::Conditional { branches, .. } => require(
                !branches.is_empty() && branches.iter().all(|b| pointer(&b.predicate)),
                "Conditional requires If, valid boolean pointers and Else",
            ),
            Self::Switch {
                selector,
                scalar,
                cases,
                ..
            } => {
                let mut seen = BTreeSet::new();
                require(
                    pointer(selector)
                        && !cases.is_empty()
                        && cases.iter().all(|c| {
                            scalar.accepts(&c.value)
                                && c.value.to_string().len() <= 256
                                && seen.insert(c.value.to_string())
                        }),
                    "Switch requires unique typed cases, a selector and Default",
                )
            }
            Self::Iterator {
                collection,
                concurrency,
                limit,
                ..
            } => require(
                pointer(collection) && (1..=32).contains(concurrency) && *limit > 0,
                "invalid Iterator collection, limit or concurrency",
            ),
            Self::Collect { retries } => require(
                *retries <= 8,
                "Collect permits at most eight retries of pure branch steps",
            ),
        }
    }
    pub(super) fn select(&self, v: &Value) -> Result<(String, String)> {
        let index = match self {
            Self::Conditional { branches, .. } => {
                let mut index = branches.len();
                for (i, b) in branches.iter().enumerate() {
                    if v.pointer(&b.predicate)
                        .and_then(Value::as_bool)
                        .ok_or_else(|| Error("Conditional requires a boolean predicate".into()))?
                    {
                        index = i;
                        break;
                    }
                }
                index
            }
            Self::Switch {
                selector,
                scalar,
                cases,
                ..
            } => {
                let key = v
                    .pointer(selector)
                    .filter(|key| scalar.accepts(key))
                    .ok_or_else(|| Error("invalid Switch selector".into()))?;
                cases
                    .iter()
                    .position(|c| c.value == *key)
                    .unwrap_or(cases.len())
            }
            _ => return Err(Error("not a routing control".into())),
        };
        Ok(self.edges().swap_remove(index))
    }
    fn transition(&self) -> Transition {
        match self {
            Self::Iterator {
                body,
                join,
                concurrency,
                ..
            } => ForEach::list(body, join).parallel(*concurrency).into(),
            Self::Collect { .. } => Transition::End,
            _ => {
                let config = self.clone();
                Transition::Route {
                    allowed: self.edges().into_iter().map(|e| e.0).collect(),
                    select: Arc::new(move |v| config.select(v).map(|e| Some(e.0))),
                }
            }
        }
    }
    pub fn node(self, id: impl Into<String>) -> Node {
        let next = self.transition();
        let output = match self {
            Self::Iterator { .. } => Contract::typed::<Vec<Value>>(),
            Self::Collect { .. } => Contract::typed::<BTreeMap<String, Value>>(),
            _ => Contract::typed::<Value>(),
        };
        Node {
            id: id.into(),
            version: "1".into(),
            input: Input::Previous,
            effect: Effect::Pure,
            output,
            next,
            task: Arc::new(Builtin(self)),
            reviewer: None,
        }
    }
}
pub fn conditional(id: &str, branches: Vec<When>, otherwise: &str) -> Node {
    Control::Conditional {
        branches,
        otherwise: otherwise.into(),
    }
    .node(id)
}
pub fn switch(id: &str, selector: &str, scalar: Scalar, cases: Vec<Case>, default: &str) -> Node {
    Control::Switch {
        selector: selector.into(),
        scalar,
        cases,
        default: default.into(),
    }
    .node(id)
}
pub fn iterator(
    id: &str,
    collection: &str,
    body: &str,
    join: &str,
    concurrency: usize,
    limit: usize,
) -> Node {
    Control::Iterator {
        collection: collection.into(),
        body: body.into(),
        join: join.into(),
        concurrency,
        limit,
    }
    .node(id)
}
pub fn collect(id: &str, next: Transition) -> Node {
    collect_with_retries(id, next, 0)
}
pub fn collect_with_retries(id: &str, next: Transition, retries: usize) -> Node {
    let mut n = Control::Collect { retries }.node(id);
    n.next = next;
    n
}
impl GraphTask for Builtin {
    fn definition_id(&self) -> Option<&str> {
        Some(self.0.id())
    }
    fn execute(&self, input: Value, _: &dyn StepHost, _: &Invocation) -> Result<TaskOutcome> {
        let output = if let Control::Iterator {
            collection, limit, ..
        } = &self.0
        {
            let items = input
                .pointer(collection)
                .and_then(Value::as_array)
                .ok_or_else(|| Error("Iterator requires an array".into()))?;
            require(
                items.len() <= *limit,
                "Iterator collection exceeds its limit",
            )?;
            Value::Array(items.clone())
        } else {
            input
        };
        Ok(TaskOutcome::Completed(output))
    }
}
pub fn collect_keys(graph: &Graph, id: &str) -> Result<Vec<String>> {
    let mut sources = graph
        .nodes
        .values()
        .filter_map(|source| match &source.next {
            Transition::Parallel { branches, join } if join == id => Some(branches),
            _ => None,
        });
    let branches = sources
        .next()
        .ok_or_else(|| Error("Collect requires a parallel join".into()))?;
    let keys: BTreeSet<_> = branches.values().cloned().collect();
    require(
        sources.next().is_none()
            && graph.start != id
            && branches.len() >= 2
            && branches.len().saturating_add(2) <= graph.max_steps
            && branches.len() == keys.len()
            && branches
                .keys()
                .all(|k| !k.trim().is_empty() && !k.contains('/'))
            && keys
                .iter()
                .all(|k| k != id && !k.trim().is_empty() && !k.contains('/')),
        "Collect requires one fork and distinct entry steps",
    )?;
    // No route from the entry may reach this join without the fork.
    let mut todo = vec![&graph.start];
    let mut seen = BTreeSet::new();
    while let Some(key) = todo.pop() {
        require(key != id, "Collect bypasses its fork")?;
        if !seen.insert(key) {
            continue;
        }
        let n = graph
            .nodes
            .get(key)
            .ok_or_else(|| Error("unknown graph node".into()))?;
        match &n.next {
            Transition::Next(to) => todo.push(to),
            Transition::Route { allowed, .. } => todo.extend(allowed),
            Transition::ForEach(plan) => todo.extend([&plan.body, &plan.join]),
            Transition::Parallel { branches, join } if join != id => {
                todo.extend(branches.values());
                todo.push(join);
            }
            _ => {}
        }
    }
    require(
        seen.iter()
            .any(|key| matches!(&graph.nodes[*key].next,Transition::Parallel{join,..} if join==id)),
        "unreachable Collect fork",
    )?;
    Ok(keys.into_iter().collect())
}
pub(super) fn validate(graph: &Graph, node: &Node) -> Result<()> {
    let Some(kind) = control(node) else {
        return require(
            !matches!(
                node.task.definition_id(),
                Some("sdk.conditional" | "sdk.switch" | "sdk.iterator" | "sdk.collect")
            ),
            "reserved control identity",
        );
    };
    kind.validate()?;
    require(
        node.version == "1" && node.effect == Effect::Pure && matches!(node.input, Input::Previous),
        "invalid control placement",
    )?;
    match kind {
        Control::Collect { .. } => {
            collect_keys(graph, &node.id)?;
            Ok(())
        }
        Control::Iterator { limit, .. } => require(
            *limit <= graph.max_steps.saturating_sub(2)
                && matches!((&node.next,kind.transition()),(Transition::ForEach(a),Transition::ForEach(b)) if *a==b),
            "Iterator transition mismatch",
        ),
        _ => require(
            matches!(&node.next,Transition::Route{allowed,..} if allowed.iter().eq(kind.edges().iter().map(|e|&e.0))),
            "control route mismatch",
        ),
    }
}
/// Apply one versioned placement without expanding its declared target set.
pub fn apply_control(graph: &mut Graph, id: &str, config: Value) -> Result<()> {
    let node = graph
        .nodes
        .get_mut(id)
        .ok_or_else(|| Error("unknown control placement".into()))?;
    let original = control(node).ok_or_else(|| Error("not an SDK control".into()))?;
    let next: Control = serde_json::from_value(config)
        .map_err(|_| Error("invalid control configuration".into()))?;
    next.validate()?;
    let allowed = original.edges();
    require(
        next.id() == original.id()
            && next
                .edges()
                .iter()
                .all(|e| allowed.iter().any(|a| a.0 == e.0)),
        "control target is outside the registered graph",
    )?;
    match (&next, original) {
        (
            Control::Iterator {
                limit, concurrency, ..
            },
            Control::Iterator {
                limit: max,
                concurrency: cap,
                ..
            },
        ) => require(
            limit <= max && concurrency <= cap,
            "Iterator exceeds registered bounds",
        )?,
        (Control::Switch { scalar, .. }, Control::Switch { scalar: ty, .. }) => {
            require(scalar == ty, "Switch type is fixed")?
        }
        (Control::Collect { retries }, Control::Collect { retries: max }) => {
            require(retries <= max, "Collect exceeds retry policy")?
        }
        _ => {}
    }
    let before = node.clone();
    if !matches!(next, Control::Collect { .. }) {
        node.next = next.transition();
    }
    node.task = Arc::new(Builtin(next));
    if let Err(error) = graph.validate() {
        graph.nodes.insert(id.to_owned(), before);
        return Err(error);
    }
    Ok(())
}
/// Read-only SDK definitions. Placements carry their own approved targets and limits.
pub fn control_definitions() -> Vec<Value> {
    let definition = |id: &str, name: &str, input: &str, output: &str, schema: Value| {
        json!({
            "id":id, "name":name, "origin":"sdk", "version":"1", "category":"control",
            "effect":"pure", "available":true, "input":input, "output":output,
            "schema":schema, "audience":"Workflow", "modes":[]
        })
    };
    vec![
        definition(
            "sdk.conditional",
            "Conditional",
            "Boolean predicates",
            "First matching branch",
            json!({"branches":"ordered predicate and target pairs","otherwise":"target"}),
        ),
        definition(
            "sdk.switch",
            "Switch",
            "Typed selector",
            "Matching case or Default",
            json!({"selector":"JSON pointer","scalar":["string","boolean","integer"],"cases":"typed value and target pairs","default":"target"}),
        ),
        definition(
            "sdk.iterator",
            "Iterator",
            "Ordered collection",
            "Results in input order",
            json!({"collection":"JSON pointer","body":"step","join":"step","concurrency":[1,32],"limit":"positive integer"}),
        ),
        definition(
            "sdk.collect",
            "Collect",
            "All required parallel branches",
            "Results keyed by step name",
            json!({"retries":[0,8]}),
        ),
    ]
}
