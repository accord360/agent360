//! Studio-only admission, private test workers and read-only observation.
use super::*;
use agent360_application::playground::{self as lab, Request, Thread, conflict, invalid, missing};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn id() -> String {
    format!(
        "{:032x}",
        u128::from_ne_bytes({
            let mut bytes = [0; 16];
            getrandom::fill(&mut bytes).expect("system randomness");
            bytes
        })
    )
}
#[derive(Default)]
pub(crate) struct Tests {
    grants: Mutex<HashMap<String, (Instant, Vec<u8>)>>,
}
impl Tests {
    fn issue(&self, binding: Value) -> Result<String> {
        let mut grants = self.grants.lock().map_err(|_| invalid())?;
        grants.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(90));
        if grants.len() >= 256 {
            return Err(invalid());
        }
        let ticket = id();
        grants.insert(
            ticket.clone(),
            (Instant::now(), Sha256::digest(binding.to_string()).to_vec()),
        );
        Ok(ticket)
    }
    fn take(&self, ticket: &str, binding: Value) -> bool {
        self.grants
            .lock()
            .ok()
            .and_then(|mut m| m.remove(ticket))
            .is_some_and(|(at, hash)| {
                at.elapsed() < Duration::from_secs(90)
                    && hash == Sha256::digest(binding.to_string()).to_vec()
            })
    }
}
async fn live_binding<S: RunStore + 'static>(
    s: &HttpState<S>,
    a: &StudioAccess,
    kind: &str,
    body: &Value,
) -> Result<Value> {
    // Both issuing and checking a proof read the synchronous catalog.
    let app = s.app.clone();
    let caller = a.caller.id().to_string();
    let kind = kind.to_owned();
    let body = body.clone();
    crate::observability::spawn_blocking(move || {
        let snapshot = app.snapshot(None)?;
        let profiles: Vec<_> = snapshot
            .components
            .values()
            .filter(|d| d.kind == "model")
            .map(|d| json!([d.id, d.config, app.model_profiles(&d.id)]))
            .collect();
        Ok(json!([
            caller,
            kind,
            body,
            snapshot.release,
            snapshot.generation,
            profiles
        ]))
    })
    .await
    .map_err(|_| Error("Studio worker failed".into()))?
}
pub(super) async fn verify_live<S: RunStore + 'static>(
    s: &HttpState<S>,
    headers: &HeaderMap,
    a: &StudioAccess,
    kind: &str,
    body: Value,
) -> std::result::Result<(), ApiError> {
    let proof = headers
        .get("x-studio-confirmation")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    if !s
        .playground
        .take(proof, live_binding(s, a, kind, &body).await?)
    {
        return Err(ApiError(
            StatusCode::PRECONDITION_REQUIRED,
            Error("Confirm published execution".into()),
        ));
    }
    Ok(())
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Command {
    Live {
        kind: String,
        body: Value,
    },
    List {
        agent: String,
        offset: Option<usize>,
    },
    Create {
        agent: String,
    },
    Read {
        agent: String,
        thread: String,
    },
    Delete {
        agent: String,
        thread: String,
    },
    Fork {
        agent: String,
        thread: String,
        run: String,
    },
    Submit {
        agent: String,
        thread: String,
        request: Request,
        proof: Option<String>,
    },
    Confirm {
        agent: String,
        thread: String,
        request: Request,
    },
    Stop {
        agent: String,
        thread: String,
        event: String,
    },
}
fn allowed<S: RunStore>(s: &HttpState<S>, a: &StudioAccess, agent: &str) -> bool {
    a.execute
        && a.preview
        && a.components.is_none()
        && s.app.has_chat_triggered_workflow(
            agent,
            &s.settings.web_surface,
            &s.settings.user_message_trigger,
        )
}
fn project(thread: &Thread, traces: bool) -> Value {
    let mut value = json!(thread);
    if !traces {
        for t in value["turns"].as_array_mut().unwrap() {
            t["prefix"] = json!([]);
            for b in t["branches"].as_array_mut().unwrap() {
                b["events"] = json!([]);
                b["spans"] = json!([]);
                b["tools"] = json!([]);
                b["before"] = Value::Null;
                b["after"] = Value::Null;
            }
        }
    }
    value
}
pub(super) async fn handle<S: RunStore + 'static>(
    State(s): State<HttpState<S>>,
    headers: HeaderMap,
    Json(cmd): Json<Command>,
) -> Reply {
    let a = access(&s, &headers)?;
    let agent = match &cmd {
        Command::Live { kind, body } => {
            if !a.execute
                || a.components.is_some()
                || !matches!(
                    kind.as_str(),
                    "playground" | "message-action" | "component-test"
                )
            {
                return Err(forbidden());
            }
            return Ok(Json(
                json!({"proof":s.playground.issue(live_binding(&s,&a,kind,body).await?)?}),
            ));
        }
        Command::List { agent, .. }
        | Command::Create { agent }
        | Command::Read { agent, .. }
        | Command::Delete { agent, .. }
        | Command::Fork { agent, .. }
        | Command::Stop { agent, .. }
        | Command::Submit { agent, .. }
        | Command::Confirm { agent, .. } => agent.clone(),
    };
    if !allowed(&s, &a, &agent) {
        return Err(forbidden());
    }
    let external = s.identity.external_test_inference(&headers);
    let worker = s.clone();
    let Json((response, job)) = query(move || operate(&s, &a, agent, external, cmd)).await?;
    if let Some((agent, thread, event, owner)) = job {
        tokio::task::spawn_blocking(move || {
            let _ = drive(&worker, &headers, &owner, &agent, &thread, &event);
        });
    }
    Ok(Json(response))
}

// A cancellation and the worker can race on the same revision. Retry only
// idempotent state transitions. Never repeat inference or spend a ticket twice.
fn control<T>(
    store: &lab::History<'_>,
    change: impl Fn(&mut lab::Threads) -> Result<T>,
) -> Result<T> {
    for _ in 0..4 {
        match store.update(now(), &change) {
            Err(e) if e.0 == conflict().0 => continue,
            other => return other,
        }
    }
    Err(conflict())
}

type Admission = (Value, Option<(String, String, String, String)>);
fn operate<S: RunStore>(
    s: &HttpState<S>,
    a: &StudioAccess,
    agent: String,
    external: bool,
    cmd: Command,
) -> Result<Admission> {
    let mut launch = None;
    s.app.check_test_surface(&agent, &s.settings.web_surface)?;
    let plan = s.app.test_plan(&agent)?;
    let store = s.app.test_history(a.caller.id(), &agent)?;
    let time = now();
    if let Command::Stop { thread, event, .. } = cmd {
        return control(&store, |list| {
            let t = list.get_mut(&thread).ok_or_else(missing)?;
            let turn = t
                .turns
                .last_mut()
                .filter(|t| t.request.event == event)
                .ok_or_else(missing)?;
            if turn.status == "running" {
                turn.sequence += 1;
                turn.status = "stopping".into()
            }
            Ok(project(t, a.traces))
        })
        .map(|value| (value, None));
    }
    let transact = |list: &mut lab::Threads| -> Result<Value> {
        match cmd {
            Command::List { offset, .. } => {
                let mut rows = list.values().collect::<Vec<_>>();
                rows.sort_by_key(|t| std::cmp::Reverse(t.expires));
                let items = rows
                    .into_iter()
                    .skip(offset.unwrap_or_default())
                    .take(lab::MAX_THREADS)
                    .map(|t| {
                        let title = t
                            .turns
                            .first()
                            .map(|t| t.request.text.chars().take(64).collect::<String>());
                        json!({"id":t.id,"expires":t.expires,"count":t.turns.len(),"title":title})
                    })
                    .collect::<Vec<_>>();
                Ok(
                    json!({"items":items,"plan":plan,"edit":a.edit,"external":external&&plan.provider.is_some(),"retention":lab::TTL,"max_turns":lab::MAX_TURNS,"max_threads":lab::MAX_THREADS}),
                )
            }
            Command::Create { .. } => {
                let t = Thread {
                    id: id(),
                    expires: time + lab::TTL,
                    plan,
                    turns: vec![],
                };
                let result = json!(t);
                list.insert(t.id.clone(), t);
                Ok(result)
            }
            Command::Read { thread, .. } => {
                Ok(project(list.get(&thread).ok_or_else(missing)?, a.traces))
            }
            Command::Delete { thread, .. } => {
                if list.get(&thread).ok_or_else(missing)?.pending() {
                    return Err(conflict());
                }
                list.remove(&thread);
                Ok(json!({"deleted":true}))
            }
            Command::Fork { thread, run, .. } => {
                let source = list.get(&thread).ok_or_else(missing)?;
                if source.plan != plan {
                    return Err(conflict());
                }
                let t = source.fork(&run, id(), time)?;
                let result = project(&t, a.traces);
                list.insert(t.id.clone(), t);
                Ok(result)
            }
            Command::Stop { .. } => unreachable!(),
            Command::Confirm {
                thread, request, ..
            } => {
                if request.draft.is_some() && !a.edit || !external || !request.external {
                    return Err(Error("Studio access denied".into()));
                }
                let t = list.get(&thread).ok_or_else(missing)?;
                s.app.validate_test(&agent, &t.plan, &request)?;
                let proof =
                    s.playground
                        .issue(json!([a.caller.id(), agent, thread, t.plan, request]))?;
                Ok(json!({"proof":proof}))
            }
            Command::Submit {
                thread,
                request,
                proof,
                ..
            } => {
                if request.draft.is_some() && !a.edit || request.external && !external {
                    return Err(Error("Studio access denied".into()));
                }
                s.app
                    .authorize(
                        &a.caller,
                        Operation::Dispatch {
                            trigger: s.settings.user_message_trigger.clone(),
                            target: Some(agent.clone()),
                            surface: Some(s.settings.web_surface.clone()),
                            thread: Some(thread.clone()),
                        },
                    )
                    .map_err(|_| Error("Studio access denied".into()))?;
                let busy = list.values().any(Thread::pending);
                let recent = list
                    .values()
                    .flat_map(|t| &t.turns)
                    .filter(|t| time < t.started + 60)
                    .count();
                let t = list.get_mut(&thread).ok_or_else(missing)?;
                s.app.validate_test(&agent, &t.plan, &request)?;
                if t.admit(request.clone(), time, id)? {
                    if busy || recent >= 30 {
                        return Err(conflict());
                    }
                    if request.external
                        && !s.playground.take(
                            proof.as_deref().unwrap_or(""),
                            json!([a.caller.id(), agent, thread, t.plan, request]),
                        )
                    {
                        return Err(Error("Studio access denied".into()));
                    }
                    launch = Some((
                        agent.clone(),
                        thread,
                        request.event,
                        a.caller.id().to_owned(),
                    ));
                }
                Ok(project(t, a.traces))
            }
            Command::Live { .. } => unreachable!(),
        }
    };
    let value = store.update(time, transact)?;
    Ok((value, launch))
}

fn drive<S: RunStore>(
    s: &HttpState<S>,
    headers: &HeaderMap,
    owner: &str,
    agent: &str,
    thread: &str,
    event: &str,
) -> Result<()> {
    let store = s.app.test_history(owner, agent)?;
    let load = || store.update(now(), |m| m.get(thread).cloned().ok_or_else(missing));
    let original = load()?;
    let turn = original
        .turns
        .last()
        .filter(|t| t.request.event == event)
        .ok_or_else(missing)?;
    let granted = || {
        s.identity.studio_access(headers).is_some_and(|a| {
            a.caller.id() == owner
                && allowed(s, &a, agent)
                && s.app
                    .authorize(
                        &a.caller,
                        Operation::Dispatch {
                            trigger: s.settings.user_message_trigger.clone(),
                            target: Some(agent.into()),
                            surface: Some(s.settings.web_surface.clone()),
                            thread: Some(thread.into()),
                        },
                    )
                    .is_ok()
                && (turn.request.draft.is_none() || a.edit)
                && (!turn.request.external || s.identity.external_test_inference(headers))
        })
    };
    let update = |i: usize, b: &lab::Branch, part: Option<&str>| {
        store.update(now(), |m| {
            let t = m
                .get_mut(thread)
                .and_then(|t| t.turns.last_mut())
                .filter(|t| t.request.event == event && t.status == "running")
                .ok_or_else(conflict)?;
            if !granted() {
                return Err(invalid());
            }
            t.sequence += 1;
            let dst = &mut t.branches[i];
            let partial = dst.answer.take().unwrap_or_default();
            *dst = b.clone();
            if let Some(part) = part {
                dst.answer = Some(partial + part)
            }
            Ok(())
        })
    };
    for (i, branch) in turn.branches.iter().enumerate() {
        if !granted()
            || s.app
                .check_test_surface(agent, &s.settings.web_surface)
                .is_err()
            || s.app
                .validate_test(agent, &original.plan, &turn.request)
                .is_err()
            || load()?.turns.last().is_none_or(|t| t.status != "running")
        {
            break;
        }
        let began = Instant::now();
        let result = s
            .app
            .test_branch(&original.plan, turn, branch.clone(), |b, part| {
                update(i, b, part)?;
                if part.is_some() && !turn.request.external {
                    std::thread::sleep(Duration::from_millis(80))
                }
                Ok(())
            });
        let b = result.unwrap_or_else(|e| {
            let mut failed = branch.clone();
            failed.status = "failed".into();
            failed.ms = Some(began.elapsed().as_millis() as u64);
            failed.spans.push(
                json!({"name":"Failed test","start":0,"duration":began.elapsed().as_micros()}),
            );
            failed.events.push(json!({"stage":"failed","ms":failed.ms}));
            failed.reason = Some(match e.0.as_str() {
                "Model request failed"
                | "Unapproved tool request blocked"
                | "No approved tool fixture" => e.0,
                _ => "Test failed validation or was interrupted".into(),
            });
            failed
        });
        if update(i, &b, None).is_err() {
            break;
        }
    }
    control(&store, |m| {
        let t = m
            .get_mut(thread)
            .and_then(|t| t.turns.last_mut())
            .filter(|t| t.request.event == event)
            .ok_or_else(missing)?;
        if t.pending() {
            let status = if t.status == "stopping" {
                "stopped"
            } else if t.branches.iter().all(|b| b.status == "completed") {
                "completed"
            } else {
                "failed"
            };
            t.end(status);
        }
        Ok(())
    })
}

#[derive(Deserialize)]
pub(super) struct Watch {
    agent: String,
    thread: String,
    event: String,
    cursor: u64,
}
pub(super) async fn events<S: RunStore + 'static>(
    State(s): State<HttpState<S>>,
    headers: HeaderMap,
    Json(w): Json<Watch>,
) -> std::result::Result<Response, ApiError> {
    let a = access(&s, &headers)?;
    if !allowed(&s, &a, &w.agent) {
        return Err(forbidden());
    }
    let owner = a.caller.id().to_string();
    let stream = futures_util::stream::unfold(Some((s, headers, owner, w)), |state| async move {
        let (s, h, owner, mut w) = state?;
        loop {
            let a = access(&s, &h).ok()?;
            if !allowed(&s, &a, &w.agent) || a.caller.id() != owner {
                return None;
            }
            let app = s.app.clone();
            let key = w.agent.clone();
            let thread = w.thread.clone();
            let viewer = owner.clone();
            let event = w.event.clone();
            let surface = s.settings.web_surface.clone();
            let (snapshot, sequence, done) = tokio::task::spawn_blocking(move || {
                app.check_test_surface(&key, &surface)?;
                app.test_history(&viewer, &key)?.update(now(), |m| {
                    let t = m.get(&thread).ok_or_else(missing)?;
                    let turn = t
                        .turns
                        .last()
                        .filter(|t| t.request.event == event)
                        .ok_or_else(missing)?;
                    Ok((project(t, a.traces), turn.sequence, !turn.pending()))
                })
            })
            .await
            .ok()?
            .ok()?;
            let access = access(&s, &h).ok()?;
            if access.caller.id() != owner
                || !allowed(&s, &access, &w.agent)
                || access.traces != a.traces
            {
                return None;
            }
            if sequence != w.cursor || done {
                let data = json!({"sequence":sequence,"snapshot":snapshot,"gap":w.cursor!=0&&sequence!=w.cursor.saturating_add(1),"done":done});
                w.cursor = sequence;
                return Some((
                    Ok::<_, Infallible>(
                        Event::default()
                            .id(sequence.to_string())
                            .data(data.to_string()),
                    ),
                    (!done).then_some((s, h, owner, w)),
                ));
            }
            tokio::time::sleep(Duration::from_millis(65)).await;
        }
    });
    Ok(Sse::new(stream).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proof_cannot_cross_users_inputs_operations_or_replay() {
        let grants = Tests::default();
        let pin = |revision: &str| json!(["user","agent","thread",{"identity":{"profiles":{"eligible":[{"revision":revision}]}}},{"text":"demo"}]);
        let confirmation = grants.issue(pin("rev1")).unwrap();
        assert!(!grants.take(&confirmation, pin("rev2")));
        let value = json!(["user", "agent", "prompt"]);
        for changed in [
            json!(["other", "agent", "prompt"]),
            json!(["user", "agent", "changed"]),
            json!(["user", "action", "prompt"]),
        ] {
            let ticket = grants.issue(value.clone()).unwrap();
            assert!(!grants.take(&ticket, changed));
            assert!(!grants.take(&ticket, value.clone()));
        }
        let ticket = grants.issue(value.clone()).unwrap();
        assert!(grants.take(&ticket, value.clone()));
        assert!(!grants.take(&ticket, value));
    }
}
