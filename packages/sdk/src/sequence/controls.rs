//! Typed lowering into the existing durable graph executor.
use super::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// A local, pure transformation. Use a bound operation for external effects.
pub fn map<I, O>(name: &str, f: impl Fn(I) -> Result<O> + Send + Sync + 'static) -> TypedStep<I, O>
where
    I: DeserializeOwned + 'static,
    O: DeserializeOwned + Serialize + 'static,
{
    TypedStep::bound(name, TypedTask::new(f), Effect::Pure)
}

/// One terminal path of a typed Conditional.
pub struct Branch<I, O> {
    nodes: Vec<Node>,
    signature: PhantomData<fn(I) -> O>,
}
fn previous(mut node: Node) -> Node {
    node.input = Input::Previous;
    node
}
impl<I, O> From<TypedStep<I, O>> for Branch<I, O> {
    fn from(step: TypedStep<I, O>) -> Self {
        Self {
            nodes: vec![previous(step.node)],
            signature: PhantomData,
        }
    }
}
impl<I, O> Branch<I, O> {
    pub fn then<T>(mut self, next: TypedStep<O, T>) -> Branch<I, T> {
        self.nodes.last_mut().expect("branch has a first step").next =
            Transition::Next(next.node.id.clone());
        self.nodes.push(previous(next.node));
        Branch {
            nodes: self.nodes,
            signature: PhantomData,
        }
    }
}
fn choose<T: DeserializeOwned + 'static>(
    test: impl Fn(&T) -> bool + Send + Sync + 'static,
    yes: String,
    no: String,
) -> Transition {
    Transition::Route {
        allowed: vec![yes.clone(), no.clone()],
        select: Arc::new(move |input| {
            let item = serde_json::from_value(input.clone())
                .map_err(|_| Error("invalid predicate input".into()))?;
            Ok(Some(if test(&item) { yes.clone() } else { no.clone() }))
        }),
    }
}
/// A typed conditional with two terminal paths and one workflow output.
pub struct ConditionalPaths(WorkflowBuilder);

impl ConditionalPaths {
    /// Both terminal paths return directly to the same structural END.
    pub fn end(self, _: builtins::End) -> Result<Graph> {
        self.0.build()
    }
}

impl<I: DeserializeOwned, O: DeserializeOwned + 'static> Sequence<I, O> {
    /// Both paths consume the same type and produce the same result. They may have different lengths.
    pub fn conditional<T: DeserializeOwned>(
        self,
        b: &mut ProjectBindings<'_>,
        test: impl Fn(&O) -> bool + Send + Sync + 'static,
        yes: impl Into<Branch<O, T>>,
        no: impl Into<Branch<O, T>>,
    ) -> Result<Graph> {
        self.conditional_paths(b, test, yes, no)?.end(builtins::END)
    }

    /// Prepare terminal paths for an explicit `.end(builtins::END)`.
    pub fn conditional_paths<T: DeserializeOwned>(
        mut self,
        b: &mut ProjectBindings<'_>,
        test: impl Fn(&O) -> bool + Send + Sync + 'static,
        yes: impl Into<Branch<O, T>>,
        no: impl Into<Branch<O, T>>,
    ) -> Result<ConditionalPaths> {
        b.require_step("sdk.conditional")?;
        if self.builder.has_explicit_graph() {
            return Err(Error("cannot mix typed paths and explicit nodes".into()));
        }
        let (yes, no) = (yes.into(), no.into());
        self.last.next = choose(test, yes.nodes[0].id.clone(), no.nodes[0].id.clone());
        Ok(ConditionalPaths(
            self.builder
                .contract::<I, T>()
                .steps(self.prefix)
                .step(self.last)
                .steps(yes.nodes)
                .steps(no.nodes),
        ))
    }

    /// Launch independent paths. The reducer receives results in declaration order.
    pub fn parallel<T: DeserializeOwned + 'static, U: DeserializeOwned + Serialize + 'static>(
        mut self,
        b: &mut ProjectBindings<'_>,
        paths: impl IntoIterator<Item = (&'static str, TypedStep<O, T>)>,
        join: &str,
        reduce: impl Fn(Vec<T>) -> Result<U> + Send + Sync + 'static,
    ) -> Result<Sequence<I, U>> {
        b.require_step("sdk.parallel")?;
        b.require_step("sdk.collect")?;
        let mut branches = BTreeMap::new();
        let mut order = vec![];
        let mut nodes = vec![];
        for (key, step) in paths {
            if key.trim().is_empty()
                || key.contains('/')
                || branches.len() >= 32
                || branches
                    .insert(key.to_owned(), step.node.id.clone())
                    .is_some()
            {
                return Err(Error("invalid or duplicate parallel branch".into()));
            }
            order.push(key);
            let mut node = previous(step.node);
            node.next = Transition::Next(join.to_owned());
            nodes.push(node);
        }
        if nodes.len() < 2 {
            return Err(Error("Parallel needs at least two branches".into()));
        }
        self.last.next = Transition::Parallel {
            branches,
            join: join.into(),
        };
        self.prefix.push(self.last);
        self.prefix.extend(nodes);
        let collect = map(join, move |mut values: BTreeMap<String, T>| {
            if values.len() != order.len() {
                return Err(Error("Collect requires every branch".into()));
            }
            let ordered = order
                .iter()
                .map(|k| {
                    values
                        .remove(*k)
                        .ok_or_else(|| Error("Collect missing branch".into()))
                })
                .collect::<Result<Vec<_>>>()?;
            reduce(ordered)
        });
        Ok(Sequence {
            builder: self.builder,
            prefix: self.prefix,
            last: previous(collect.node),
            signature: PhantomData,
        })
    }

    /// Evaluate the predicate on the seed and on each completed body output.
    pub fn iterate<T>(
        self,
        b: &mut ProjectBindings<'_>,
        guard: &str,
        limit: usize,
        test: impl Fn(&O) -> bool + Send + Sync + 'static,
        body: TypedStep<O, O>,
        finish: TypedStep<O, T>,
    ) -> Result<Sequence<I, T>> {
        b.require_step("sdk.iterate")?;
        let gate = TypedStep::<O, O>::bound(
            guard,
            Repeat {
                body: body.node.id.clone(),
                limit,
            },
            Effect::Pure,
        );
        let mut seq = self.then(gate.version(format!("1-limit-{limit}")));
        seq.last.next = choose(test, body.node.id.clone(), finish.node.id.clone());
        seq.prefix.push(seq.last);
        let mut body = previous(body.node);
        body.next = Transition::Next(guard.into());
        seq.prefix.push(body);
        Ok(Sequence {
            builder: seq.builder,
            prefix: seq.prefix,
            last: previous(finish.node),
            signature: PhantomData,
        })
    }
}
struct Repeat {
    body: String,
    limit: usize,
}
impl GraphTask for Repeat {
    fn repeat_limit(&self) -> Option<(&str, usize)> {
        Some((&self.body, self.limit))
    }
    fn execute(&self, input: Value, _: &dyn StepHost, _: &Invocation) -> Result<TaskOutcome> {
        Ok(TaskOutcome::Completed(input))
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Indexed<T> {
    pub index: usize,
    #[serde(flatten)]
    pub outcome: ItemOutcome<T>,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemOutcome<T> {
    Output(T),
    Error(String),
}
pub struct Each {
    max: usize,
    concurrency: usize,
}
impl Each {
    pub fn max_items(max: usize) -> Self {
        Self {
            max,
            concurrency: 1,
        }
    }
    pub fn concurrency(mut self, count: usize) -> Self {
        self.concurrency = count;
        self
    }
}
impl<I, O> Sequence<I, O> {
    fn traverse<T>(
        mut self,
        b: &mut ProjectBindings<'_>,
        body: Node,
        join: Node,
        plan: ForEach,
    ) -> Result<Sequence<I, T>> {
        b.require_step("sdk.for-each")?;
        self.last.next = plan.into();
        self.prefix.push(self.last);
        let mut body = previous(body);
        body.next = Transition::Next(join.id.clone());
        self.prefix.push(body);
        Ok(Sequence {
            builder: self.builder,
            prefix: self.prefix,
            last: previous(join),
            signature: PhantomData,
        })
    }
    pub fn range<T, U>(
        self,
        b: &mut ProjectBindings<'_>,
        bounds: std::ops::Range<i64>,
        body: TypedStep<i64, T>,
        join: TypedStep<Vec<T>, U>,
    ) -> Result<Sequence<I, U>> {
        let plan = ForEach::range(bounds.start, bounds.end, 1, &body.node.id, &join.node.id);
        self.traverse(b, body.node, join.node, plan)
    }
}
impl<I, O> Sequence<I, Vec<O>> {
    pub fn for_each<T, U>(
        self,
        b: &mut ProjectBindings<'_>,
        options: Each,
        body: TypedStep<O, T>,
        join: TypedStep<Vec<T>, U>,
    ) -> Result<Sequence<I, U>> {
        let plan = ForEach::list(&body.node.id, &join.node.id)
            .max_items(options.max)
            .parallel(options.concurrency);
        self.traverse(b, body.node, join.node, plan)
    }
    pub fn for_each_collect_errors<T, U>(
        self,
        b: &mut ProjectBindings<'_>,
        options: Each,
        body: TypedStep<O, T>,
        join: TypedStep<Vec<Indexed<T>>, U>,
    ) -> Result<Sequence<I, U>> {
        let plan = ForEach::list(&body.node.id, &join.node.id)
            .max_items(options.max)
            .parallel(options.concurrency)
            .collect_errors();
        self.traverse(b, body.node, join.node, plan)
    }
}
