//! A bounded, indexed map over one graph task (including a workflow call).
use super::*;
use serde_json::json;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Items {
    List,
    Range { start: i64, end: i64, step: i64 },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForEach {
    pub items: Items,
    pub body: String,
    pub join: String,
    pub concurrency: usize,
    pub collect_errors: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_items: Option<usize>,
}
impl ForEach {
    /// Iterate the array returned by the preceding task.
    pub fn list(body: impl Into<String>, join: impl Into<String>) -> Self {
        Self {
            items: Items::List,
            body: body.into(),
            join: join.into(),
            concurrency: 1,
            collect_errors: false,
            max_items: None,
        }
    }
    /// Integer range with an exclusive end and signed nonzero stride.
    pub fn range(
        start: i64,
        end: i64,
        step: i64,
        body: impl Into<String>,
        join: impl Into<String>,
    ) -> Self {
        Self {
            items: Items::Range { start, end, step },
            ..Self::list(body, join)
        }
    }
    pub fn max_items(mut self, limit: usize) -> Self {
        self.max_items = Some(limit);
        self
    }
    pub fn parallel(mut self, limit: usize) -> Self {
        self.concurrency = limit;
        self
    }
    pub fn collect_errors(mut self) -> Self {
        self.collect_errors = true;
        self
    }
    pub(super) fn validate(&self, g: &Graph, source: &str) -> Result<()> {
        if let Some(n) = self.max_items
            && (n == 0 || n > g.max_steps.saturating_sub(2))
        {
            return Err(Error(
                "For Each requires a positive limit within the graph budget".into(),
            ));
        }
        if !(1..=32).contains(&self.concurrency)
            || matches!(self.items, Items::Range { step: 0, .. })
        {
            return Err(Error(
                "For Each requires concurrency 1..=32 and a nonzero range step".into(),
            ));
        }
        let body = g
            .nodes
            .get(&self.body)
            .ok_or_else(|| Error("unknown For Each body".into()))?;
        if self.body == self.join
            || self.body == source
            || self.join == source
            || !matches!(body.input, Input::Previous)
            || !matches!(&body.next,Transition::Next(id) if *id==self.join)
            || !g
                .nodes
                .get(&self.join)
                .is_some_and(|n| matches!(n.input, Input::Previous))
        {
            return Err(Error("For Each requires distinct body and join nodes using Previous, with body pointing to join".into()));
        }
        Ok(())
    }
    fn values(&self, output: Value, budget: usize) -> Result<Vec<Value>> {
        let budget = self.max_items.unwrap_or(budget).min(budget);
        let over = || Error("For Each exceeds graph step budget or item limit".into());
        match self.items {
            Items::List => match output {
                Value::Array(v) if v.len() <= budget => Ok(v),
                Value::Array(_) => Err(over()),
                _ => Err(Error("For Each requires an array".into())),
            },
            Items::Range { start, end, step } => {
                let mut i = start;
                let mut result = Vec::new();
                while if step > 0 { i < end } else { i > end } {
                    if result.len() >= budget {
                        return Err(over());
                    }
                    result.push(json!(i));
                    let Some(next) = i.checked_add(step) else {
                        break;
                    };
                    i = next;
                }
                Ok(result)
            }
        }
    }
    pub(super) fn run(
        &self,
        g: &Graph,
        s: &Session<'_>,
        host: &dyn StepHost,
        path: &str,
        output: Value,
    ) -> Result<Option<Value>> {
        let prefix = format!("{path}/item:");
        let run = s.snapshot();
        let other = run.steps.keys().filter(|k| !k.starts_with(&prefix)).count();
        let values = self.values(output, g.max_steps.saturating_sub(other + 1))?;
        let mut joined = Vec::with_capacity(values.len());
        let execute = |(index, item): (usize, Value)| {
            let key = format!("{prefix}{index}");
            let result = walk(
                g,
                s,
                host,
                &self.body,
                &key,
                item,
                Some(Stop {
                    id: &self.join,
                    collect: self.collect_errors,
                }),
            )?;
            Ok::<_, Error>(result.map(|mut v| {
                if self.collect_errors {
                    v["index"] = json!(index)
                }
                v
            }))
        };
        let mut pending = values.into_iter().enumerate();
        loop {
            s.check_control()?;
            let chunk: Vec<_> = pending.by_ref().take(self.concurrency).collect();
            if chunk.is_empty() {
                break;
            }
            // Drain all started work before observing failure or suspension. Never
            // schedule a later window until its predecessors are durably resolved.
            let results = if self.concurrency == 1 {
                chunk.into_iter().map(execute).collect::<Vec<_>>()
            } else {
                std::thread::scope(|scope| {
                    let mut handles = Vec::new();
                    for item in chunk {
                        handles.push(
                            std::thread::Builder::new()
                                .spawn_scoped(scope, move || execute(item))
                                .map_err(|_| Error("unable to start For Each worker".into()))?,
                        );
                    }
                    Ok::<_, Error>(
                        handles
                            .into_iter()
                            .map(|h| {
                                h.join().unwrap_or_else(|_| {
                                    Err(Error("For Each worker panicked".into()))
                                })
                            })
                            .collect::<Vec<_>>(),
                    )
                })?
            };
            let done = results
                .into_iter()
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .collect::<Option<Vec<_>>>();
            let Some(done) = done else { return Ok(None) };
            joined.extend(done);
        }
        Ok(Some(Value::Array(joined)))
    }
}
impl From<ForEach> for Transition {
    fn from(value: ForEach) -> Self {
        Self::ForEach(value)
    }
}
