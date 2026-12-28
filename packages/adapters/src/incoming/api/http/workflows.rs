//! Opt-in API for reviewed data workflows. Mount next to the ordinary application router.
use super::{
    Arc, DefaultBodyLimit, Event, HeaderMap, IdentityVerifier, Infallible, IntoResponse, Json,
    Path, Response, Router, Sse, State, StatusCode, Value, post,
};
use agent360_application::{VerifiedCaller, workflows::*};
use agent360_core::Result;
use axum::{extract::Query, routing::get};
use serde::{Deserialize, Serialize};

#[derive(Clone)]
struct Service {
    engine: Arc<Engine>,
    identity: Arc<dyn IdentityVerifier>,
    permits: Arc<tokio::sync::Semaphore>,
}
type Reply = std::result::Result<Json<Value>, StatusCode>;
impl Service {
    fn caller(&self, h: &HeaderMap) -> std::result::Result<VerifiedCaller, StatusCode> {
        self.identity
            .verify(h)
            .map_err(|_| StatusCode::UNAUTHORIZED)
    }
    async fn call<T: Serialize + Send + 'static>(
        &self,
        h: HeaderMap,
        f: impl FnOnce(&Engine, &VerifiedCaller) -> Result<T> + Send + 'static,
    ) -> Reply {
        let who = self.caller(&h)?;
        let e = self.engine.clone();
        let permit = self
            .permits
            .clone()
            .try_acquire_owned()
            .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
        let value = crate::observability::spawn_blocking(move || {
            let _permit = permit;
            f(&e, &who)
        })
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map_err(|err| match err.0.as_str() {
            "workflow unavailable" => StatusCode::FORBIDDEN,
            "invalid workflow contract" => StatusCode::UNPROCESSABLE_ENTITY,
            _ => StatusCode::CONFLICT,
        })?;
        Ok(Json(
            serde_json::to_value(value).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        ))
    }
}
#[derive(Deserialize)]
struct History {
    #[serde(default)]
    offset: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pause {
    paused: bool,
}

pub fn router(engine: Arc<Engine>, identity: Arc<dyn IdentityVerifier>) -> Router {
    let routes = Router::new();
    async fn publish(
        State(s): State<Service>,
        h: HeaderMap,
        Json(batch): Json<Vec<Definition>>,
    ) -> Reply {
        s.call(h, move |e, c| e.publish(c, batch)).await
    }
    let routes = routes.route("/v1/workflows/definitions", post(publish));
    let routes = routes.route(
        "/v1/workflows/definitions/{id}",
        get(
            |State(s): State<Service>, h: HeaderMap, Path(id): Path<String>| async move {
                s.call(h, move |e, c| e.definition(c, &id)).await
            },
        ),
    );
    let routes = routes.route(
        "/v1/workflows/runs",
        post(
            |State(s): State<Service>, h: HeaderMap, Json(req): Json<Start>| async move {
                s.call(h, move |e, c| e.start(c, req)).await
            },
        ),
    );
    let routes = routes.route(
        "/v1/workflows/runs/{id}",
        get(
            |State(s): State<Service>, h: HeaderMap, Path(id): Path<String>| async move {
                s.call(h, move |e, c| e.inspect(c, &id)).await
            },
        ),
    );
    let routes = routes.route(
        "/v1/workflows/runs/{id}/answer",
        post(
            |State(s): State<Service>,
             h: HeaderMap,
             Path(id): Path<String>,
             Json(req): Json<Answer>| async move {
                s.call(h, move |e, c| e.answer(c, &id, req)).await
            },
        ),
    );
    let routes = routes.route(
        "/v1/workflows/runs/{id}/resume",
        post(
            |State(s): State<Service>, h: HeaderMap, Path(id): Path<String>| async move {
                s.call(h, move |e, c| e.drive(c, &id)).await
            },
        ),
    );
    let routes = routes.route(
        "/v1/workflows/runs/{id}/cancel",
        post(
            |State(s): State<Service>, h: HeaderMap, Path(id): Path<String>| async move {
                s.call(h, move |e, c| e.cancel(c, &id)).await
            },
        ),
    );
    let routes = routes.route(
        "/v1/workflows/runs/{id}/replay",
        post(
            |State(s): State<Service>,
             h: HeaderMap,
             Path(id): Path<String>,
             Json(req): Json<Replay>| async move {
                s.call(h, move |e, c| e.replay(c, &id, req)).await
            },
        ),
    );
    let routes = routes.route("/v1/workflows/runs/{id}/events", get(events));
    let routes = routes.route(
        "/v1/admin/schedules",
        get(|State(s): State<Service>, h: HeaderMap| async move {
            s.call(h, move |e, c| e.schedules(c)).await
        }),
    );
    let routes = routes.route(
        "/v1/admin/schedules/{id}",
        get(
            |State(s): State<Service>,
             h: HeaderMap,
             Path(id): Path<String>,
             Query(q): Query<History>| async move {
                s.call(h, move |e, c| e.history(c, &id, q.offset, 32)).await
            },
        )
        .post(
            |State(s): State<Service>,
             h: HeaderMap,
             Path(id): Path<String>,
             Json(p): Json<Pause>| async move {
                s.call(h, move |e, c| e.pause_schedule(c, &id, p.paused))
                    .await
            },
        ),
    );
    routes
        .layer(DefaultBodyLimit::max(1048576))
        .layer(axum::middleware::map_response(
            |mut response: Response| async move {
                response.headers_mut().insert(
                    "cache-control",
                    axum::http::HeaderValue::from_static("no-store"),
                );
                response
            },
        ))
        .with_state(Service {
            engine,
            identity,
            permits: Arc::new(tokio::sync::Semaphore::new(8)),
        })
}
async fn events(
    State(s): State<Service>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> std::result::Result<Response, StatusCode> {
    let who = s.caller(&h)?;
    let after = match h.get("last-event-id") {
        None => 0,
        Some(raw) => raw
            .to_str()
            .ok()
            .and_then(|x| x.strip_prefix(&format!("{id}:")))
            .and_then(|x| x.parse::<u64>().ok())
            .ok_or(StatusCode::BAD_REQUEST)?,
    };
    let subject = who.id().to_owned();
    let subscription = Arc::new(
        crate::observability::spawn_blocking(move || s.engine.subscribe(&who, &id))
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .map_err(|_| StatusCode::FORBIDDEN)?,
    );
    let read = move |cursor| {
        let sub = subscription.clone();
        async move {
            crate::observability::spawn_blocking(move || sub.page(cursor))
                .await
                .ok()?
                .ok()
        }
    };
    let first = read(after).await.ok_or(StatusCode::FORBIDDEN)?;
    let stream = futures_util::stream::unfold(
        (Some(first), after, false, read, h, s.identity, subject),
        |(first, mut cursor, end, read, h, identity, subject)| async move {
            if end {
                return None;
            }
            let mut next = first;
            loop {
                let page = if let Some(p) = next.take() {
                    p
                } else {
                    if !identity
                        .verify(&h)
                        .is_ok_and(|caller| caller.id() == subject)
                    {
                        return None;
                    }
                    read(cursor).await?
                };
                let stop = page.snapshot.status != Status::Running && page.events.len() < 64;
                if page.cursor != cursor || stop || page.gap || !page.progress.is_empty() {
                    cursor = page.cursor;
                    let msg = Event::default()
                        .id(format!("{}:{cursor}", page.snapshot.id))
                        .event(if page.gap { "gap" } else { "workflow" })
                        .json_data(page)
                        .ok()?;
                    return Some((
                        Ok::<_, Infallible>(msg),
                        (None, cursor, stop, read, h, identity, subject),
                    ));
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        },
    );
    Ok(Sse::new(stream)
        .keep_alive(axum::response::sse::KeepAlive::default())
        .into_response())
}

/// Run on a dedicated host task. Callers choose the schedule allowlist and supply
/// a verified worker. Dropping the sender or sending true drains the current pass.
pub async fn supervise(
    engine: Arc<Engine>,
    worker: VerifiedCaller,
    schedules: Vec<String>,
    period: std::time::Duration,
    mut stop: tokio::sync::watch::Receiver<bool>,
    report: impl Fn(usize, usize) + Send + 'static,
) -> Result<()> {
    if period < std::time::Duration::from_millis(100)
        || schedules.len() > 256
        || schedules
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != schedules.len()
    {
        return Err(agent360_core::Error(
            "invalid workflow worker configuration".into(),
        ));
    }
    let schedules = Arc::new(schedules);
    let mut interval = tokio::time::interval(period);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        if *stop.borrow() {
            return Ok(());
        }
        tokio::select! {
            biased;
            changed=stop.changed()=>{if changed.is_err(){return Ok(());}continue;}
            _=interval.tick()=>{}
        }
        let engine = engine.clone();
        let worker = worker.clone();
        let schedules = schedules.clone();
        let (mut advanced, mut failed) = (0, 0);
        let metrics = crate::observability::spawn_blocking(move || {
            match engine.recover_due(&worker, 32) {
                Ok(results) => {
                    for (_, result) in results {
                        if result.is_ok() {
                            advanced += 1;
                        } else {
                            failed += 1;
                        }
                    }
                }
                Err(_) => failed += 1,
            }
            for id in schedules.iter() {
                match engine.tick(&worker, id, agent360_core::unix_time_ms()) {
                    Ok(Some(f)) if f.status.is_some() => advanced += 1,
                    Ok(None) => (),
                    _ => failed += 1,
                }
            }
            (advanced, failed)
        })
        .await
        .map_err(|_| agent360_core::Error("workflow worker interrupted".into()))?;
        report(metrics.0, metrics.1);
    }
}
