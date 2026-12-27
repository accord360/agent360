use super::*;

fn compatible(a: &Value, b: &Value) -> bool {
    a == b
        || (a["type"] == b["type"]
            && b.as_object().is_some_and(|m| {
                m.iter().all(|(k, v)| {
                    matches!(k.as_str(), "title" | "description") || a.get(k) == Some(v)
                })
            }))
}
fn identifier(path: &str) -> bool {
    path.len() <= 256 && (path.is_empty() || path.starts_with('/'))
}
fn budget(r: &Retry) -> Result<()> {
    check(r.retries <= 10 && r.delay_ms <= 86_400_000)
}
struct Inspector<'a> {
    engine: &'a Engine,
    catalog: &'a Map<String, Definition>,
    plan: Plan,
    stack: Set<String>,
    features: Set<&'static str>,
    count: usize,
}
impl Inspector<'_> {
    fn visit(&mut self, id: &str, depth: usize) -> Result<()> {
        check(depth <= 12 && !self.stack.contains(id))?;
        if self.plan.defs.contains_key(id) {
            return Ok(());
        }
        let d = self.catalog.get(id).ok_or_else(invalid)?.clone();
        check(name(&d.id) && d.id == id && name(&d.version) && (1..=1024).contains(&d.max_steps))?;
        for v in [&d.input, &d.output, &d.state] {
            crate::agent_schema::compile("definition", v)?;
        }
        check(d.state["type"] == "object" && d.state["additionalProperties"] == false)?;
        budget(&d.retry)?;
        self.stack.insert(id.into());
        let (out, _) = self.block(&d.steps, &d, d.input.clone(), depth)?;
        if let Some(v) = out {
            check(compatible(&v, &d.output))?;
        }
        self.stack.remove(id);
        self.plan.defs.insert(id.into(), d);
        Ok(())
    }
    fn block(
        &mut self,
        steps: &[Step],
        d: &Definition,
        input: Value,
        depth: usize,
    ) -> Result<(Option<Value>, Set<String>)> {
        check(depth <= 12 && !steps.is_empty())?;
        let mut prev = (!input.is_null()).then_some(input);
        let mut ids = Set::new();
        let mut writes = Set::new();
        for s in steps {
            self.count += 1;
            check(
                self.count <= 512
                    && name(&s.id)
                    && ids.insert(&s.id)
                    && s.metadata.is_object()
                    && s.metadata.to_string().len() <= 4096
                    && s.description.len() <= 512,
            )?;
            if let Some(p) = &s.retry {
                budget(p)?;
            }
            for k in s.read.union(&s.write) {
                check(name(k) && d.state["properties"].get(k).is_some())?;
            }
            if let Some(value) = &s.on_failure {
                let Op::Call { binding } = &s.op else {
                    return Err(invalid());
                };
                let b = self.engine.bindings.get(binding).ok_or_else(invalid)?;
                check(b.pure)?;
                validate(&b.output, value)?;
            }
            writes.extend(s.write.iter().cloned());
            let edge = |schema: &Value| check(prev.as_ref().is_none_or(|v| compatible(v, schema)));
            prev = match &s.op {
                Op::Call { binding } => {
                    let b = self.engine.bindings.get(binding).ok_or_else(invalid)?;
                    edge(&b.input)?;
                    self.plan.versions.insert(
                        binding.clone(),
                        agent360_core::catalog::git::digest(&(
                            &b.version, &b.input, &b.output, b.pure,
                        ))?,
                    );
                    self.features
                        .insert(if b.pure { "call" } else { "effects" });
                    Some(b.output.clone())
                }
                Op::Map { fields } => {
                    check(
                        fields.len() <= 64 && fields.iter().all(|(k, v)| name(k) && identifier(v)),
                    )?;
                    None
                }
                Op::Ask { prompt, answer } => {
                    self.features.insert("wait");
                    check(prompt.to_string().len() <= 8192)?;
                    crate::agent_schema::compile("answer", answer)?;
                    Some(answer.clone())
                }
                Op::Sleep { delay_ms } => {
                    self.features.insert("timer");
                    check(*delay_ms <= 31_536_000_000)?;
                    prev.clone()
                }
                Op::SleepUntil { .. } => {
                    self.features.insert("timer");
                    prev.clone()
                }
                Op::Exit => {
                    edge(&d.output)?;
                    Some(d.output.clone())
                }
                Op::Child { workflow } => {
                    self.features.insert("nested");
                    self.visit(workflow, depth + 1)?;
                    let child = &self.plan.defs[workflow];
                    edge(&child.input)?;
                    if let Some(required) = child.state["required"].as_array() {
                        check(
                            required
                                .iter()
                                .all(|k| k.as_str().is_some_and(|field| s.read.contains(field))),
                        )?;
                    }
                    for k in s.read.union(&s.write) {
                        check(child.state["properties"].get(k) == d.state["properties"].get(k))?;
                    }
                    Some(child.output.clone())
                }
                Op::Branch {
                    paths,
                    ordered_overwrite,
                } => {
                    self.features.insert("parallel");
                    check((1..=16).contains(&paths.len()))?;
                    let mut labels = Set::new();
                    let mut seen = Set::new();
                    for path in paths {
                        check(
                            name(&path.id) && labels.insert(&path.id) && identifier(&path.pointer),
                        )?;
                        let (_, keys) = self.block(
                            &path.steps,
                            d,
                            prev.clone().unwrap_or(Value::Null),
                            depth + 1,
                        )?;
                        for k in keys {
                            check(seen.insert(k.clone()) || ordered_overwrite.contains(&k))?;
                            writes.insert(k);
                        }
                    }
                    check(ordered_overwrite.is_subset(&seen))?;
                    None
                }
                Op::Each {
                    body,
                    limit,
                    concurrency,
                } => {
                    self.features.insert("parallel");
                    check((1..=256).contains(limit) && (1..=16).contains(concurrency))?;
                    if let Some(v) = &prev {
                        check(v["type"] == "array")?;
                    }
                    let (_, keys) = self.block(
                        body,
                        d,
                        prev.as_ref().map_or(Value::Null, |v| v["items"].clone()),
                        depth + 1,
                    )?;
                    check(keys.is_empty())?;
                    None
                }
                Op::Repeat {
                    body,
                    pointer,
                    limit,
                    ..
                } => {
                    check((1..=256).contains(limit) && identifier(pointer))?;
                    let (out, keys) =
                        self.block(body, d, prev.clone().unwrap_or(Value::Null), depth + 1)?;
                    if let (Some(a), Some(b)) = (&out, &prev) {
                        check(compatible(a, b))?;
                    }
                    writes.extend(keys);
                    out
                }
            };
        }
        Ok((prev, writes))
    }
}
impl Engine {
    fn catalog(&self) -> Result<(Option<u64>, Map<String, Definition>)> {
        match self.db.load(&self.scope, "definitions")? {
            None => Ok((None, Map::new())),
            Some(v) => Ok((Some(v.revision), decode(v.value)?)),
        }
    }
    fn compile(&self, catalog: &Map<String, Definition>, id: &str, runner: &str) -> Result<Plan> {
        let mut i = Inspector {
            engine: self,
            catalog,
            plan: Plan {
                workflow: id.into(),
                defs: Map::new(),
                versions: Map::new(),
                runner: runner.into(),
                release: self.release.clone(),
            },
            features: Set::from(["fence", "cancel", "deadline", "subject", "wait", "timer"]),
            stack: Set::new(),
            count: 0,
        };
        i.visit(id, 0)?;
        // Include repeated references to the same child. Limit the total number of
        // live scoped threads, including parents blocked on their own children.
        width(&i.plan, &i.plan.defs[id].steps, &mut Map::new(), 0)?;
        if runner != "native" {
            let r = self.runners.get(runner).ok_or_else(denied)?;
            check(i.features.iter().all(|f| r.supports(f)))?;
            i.plan.versions.insert("@runner".into(), r.version().into());
        }
        Ok(i.plan)
    }
    pub(super) fn plan(&self, id: &str, runner: &str) -> Result<Plan> {
        self.compile(&self.catalog()?.1, id, runner)
    }
    pub(super) fn verify_plan(&self, p: &Plan) -> Result<()> {
        check(
            p.release == self.release
                && self.compile(&p.defs, &p.workflow, &p.runner)?.versions == p.versions,
        )
    }
    pub fn definition(&self, caller: &VerifiedCaller, id: &str) -> Result<Definition> {
        self.allow(caller.id(), Permission::ReadDefinition, id)?;
        self.catalog()?.1.remove(id).ok_or_else(denied)
    }
    /// Publish the complete reviewed batch with one optimistic write.
    pub fn publish(&self, caller: &VerifiedCaller, batch: Vec<Definition>) -> Result<u64> {
        check((1..=64).contains(&batch.len()))?;
        let (rev, mut catalog) = self.catalog()?;
        let mut ids = Set::new();
        for d in batch {
            self.allow(caller.id(), Permission::Publish, &d.id)?;
            check(ids.insert(d.id.clone()))?;
            if let Some(old) = catalog.get(&d.id) {
                check(old.version != d.version || encode(old)? == encode(&d)?)?;
            }
            catalog.insert(d.id.clone(), d);
        }
        check(catalog.len() <= 256)?;
        let v = encode(&catalog)?;
        check(v.to_string().len() <= 1048576)?;
        for id in catalog.keys() {
            self.compile(&catalog, id, "native")?;
        }
        self.db.compare_exchange(&self.scope, "definitions", rev, v)
    }
}

fn width(
    plan: &Plan,
    steps: &[Step],
    cache: &mut Map<String, usize>,
    depth: usize,
) -> Result<usize> {
    check(depth <= 12)?;
    let mut max = 0;
    for step in steps {
        let cost = match &step.op {
            Op::Child { workflow } => {
                if let Some(n) = cache.get(workflow) {
                    *n
                } else {
                    let n = width(plan, &plan.defs[workflow].steps, cache, depth + 1)?;
                    cache.insert(workflow.clone(), n);
                    n
                }
            }
            Op::Each {
                body, concurrency, ..
            } => concurrency * (1 + width(plan, body, cache, depth + 1)?),
            Op::Repeat { body, .. } => width(plan, body, cache, depth + 1)?,
            Op::Branch { paths, .. } => {
                let mut n = 0;
                for p in paths {
                    n += 1 + width(plan, &p.steps, cache, depth + 1)?;
                }
                n
            }
            _ => 0,
        };
        max = max.max(cost);
        check(max <= 64)?;
    }
    Ok(max)
}
