use super::*;
mod playground;
mod run_browser;
mod surfaces;
use axum::{http::header, routing::get};
pub(super) use playground::Tests;

/// Implementations establish authorization independently of chat authentication.
#[derive(Clone)]
pub struct StudioAccess {
    pub caller: VerifiedCaller,
    pub traces: bool,
    pub execute: bool,
    pub edit: bool,
    pub preview: bool,
    pub publish: bool,
    /// None grants access to the full catalog of this application.
    pub components: Option<std::collections::BTreeSet<String>>,
}
impl StudioAccess {
    fn allows_config<S: RunStore>(&self, app: &Application<'_, S>, key: &str) -> bool {
        if self.components.is_some()
            && let Some(id) = key.strip_prefix("step/")
            && let Ok([flow, node]) = serde_json::from_str::<[String; 2]>(id)
            && let Ok(graph) = app.workflow(&flow)
            && graph
                .nodes
                .get(&node)
                .and_then(agent360_application::control)
                .is_some()
        {
            return self.permits(key)
                && self.permits(&format!("workflow/{flow}"))
                && graph
                    .nodes
                    .keys()
                    .all(|id| self.permits(&format!("step/{}", json!([flow, id]))));
        }
        if !key.starts_with("step-schema/") {
            return self.permits(key);
        }
        self.permits_registrations(&app.step_schema_uses(key))
    }
    fn permits_registrations(&self, uses: &[(String, String)]) -> bool {
        !uses.is_empty()
            && uses.iter().all(|(flow, node)| {
                self.permits(&format!("workflow/{flow}"))
                    && self.permits(&format!("step/{}", json!([flow, node])))
            })
    }
    fn permits(&self, key: &str) -> bool {
        let Some(grants) = self.components.as_ref() else {
            return true;
        };
        if let Some(raw) = key.strip_prefix("agent-tool/") {
            let Ok([agent, tool]) = serde_json::from_str::<[String; 2]>(raw) else {
                return false;
            };
            return grants.contains(key)
                && grants.contains(&format!("agent/{agent}"))
                && grants.contains(&format!("tool/{tool}"));
        }
        if let Some(agent) = key.strip_prefix("model/") {
            return grants.contains(key) && grants.contains(&format!("agent/{agent}"));
        }
        if let Some(raw) = key
            .strip_prefix("surface-option/")
            .or_else(|| key.strip_prefix("binding/"))
        {
            let Ok([agent, surface]) = serde_json::from_str::<[String; 2]>(raw) else {
                return false;
            };
            return grants.contains(&format!("agent/{agent}"))
                && grants.contains(&format!("surface/{surface}"))
                && grants.contains(&format!("binding/{raw}"));
        }
        grants.contains(key)
    }
}
pub(super) fn routes<S: RunStore + 'static>() -> Router<HttpState<S>> {
    Router::new()
        .route("/v1/admin/definitions", get(definitions::<S>))
        .route(
            "/v1/admin/services",
            get(services::<S>).post(review_access::<S>),
        )
        .route("/v1/admin/harness-metrics", get(harness_metrics::<S>))
        .route("/v1/admin/runs", get(runs::<S>))
        .route("/v1/admin/runs/search", post(run_browser::search::<S>))
        .route("/v1/admin/runs/{id}/exchange", get(exchange::<S>))
        .route("/v1/admin/runs/{id}/trace", get(trace::<S>))
        .route("/v1/admin/runs/{id}/events", get(history_stream::<S>))
        .route("/v1/admin/component-test", post(test_component::<S>))
        .route("/v1/admin/step-test", post(test_step::<S>))
        .route("/v1/admin/message-preview", post(message_preview::<S>))
        .route("/v1/admin/message-action", post(playground_action::<S>))
        .route("/v1/admin/agent-tests", post(playground::handle::<S>))
        .route(
            "/v1/admin/agent-tests/stream",
            post(playground::events::<S>),
        )
        .route("/v1/admin/playground", post(playground::<S>))
        .route("/v1/admin/capabilities", get(capabilities::<S>))
        .route(
            "/v1/admin/deployment",
            get(deployment::<S>).post(activate::<S>),
        )
        .route("/v1/admin/application", get(application::<S>))
        .route("/v1/admin/registry", get(registry::<S>))
        .route("/v1/admin/components", get(list::<S>))
        .route("/v1/admin/components/{kind}/{id}", get(detail::<S>))
        .route(
            "/v1/admin/components/{kind}/{id}/versions",
            get(history::<S>),
        )
        .route(
            "/v1/admin/agents/{id}/surfaces/{surface}",
            post(surfaces::handle::<S>),
        )
        .route("/v1/admin/agents/{id}/versions", get(agent_versions::<S>))
        .route("/v1/admin/agents/{id}/restore", post(restore_agent::<S>))
        .route("/v1/admin/drafts", post(save::<S>))
        .route("/v1/admin/drafts/publish", post(publish_many::<S>))
        .route("/v1/admin/drafts/{id}/{action}", post(action::<S>))
        .layer(axum::middleware::map_response(
            |mut response: Response| async move {
                response.headers_mut().insert(
                    header::CACHE_CONTROL,
                    header::HeaderValue::from_static("private, no-store"),
                );
                response
            },
        ))
}
// A local linked host has one checkout. Keep database writes disabled even if
// its Studio gateway or development writer goes offline.
fn linked() -> bool {
    std::env::var_os("AGENT360_STUDIO_LINKED").is_some()
        || std::env::var_os("AGENT360_WORKSPACE_ROOT").is_some()
}
fn access<S>(
    state: &HttpState<S>,
    headers: &HeaderMap,
) -> std::result::Result<StudioAccess, ApiError> {
    state.identity.studio_access(headers).ok_or_else(|| {
        ApiError(
            StatusCode::UNAUTHORIZED,
            Error("Studio authentication required".into()),
        )
    })
}
fn forbidden() -> ApiError {
    ApiError(StatusCode::FORBIDDEN, Error("Studio access denied".into()))
}
async fn query<T: Serialize + Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> std::result::Result<Json<T>, ApiError> {
    crate::observability::spawn_blocking(work)
        .await
        .map_err(|_| {
            ApiError(
                StatusCode::INTERNAL_SERVER_ERROR,
                Error("Studio worker failed".into()),
            )
        })?
        .map(Json)
        .map_err(|e| match e.0.as_str() {
            msg if msg.starts_with("Agent schema ") || msg.starts_with("Step schema ") => {
                ApiError(StatusCode::UNPROCESSABLE_ENTITY, e)
            }
            "catalog generation conflict" => ApiError(StatusCode::CONFLICT, e),
            "invalid agent test"
            | "component test failed"
            | "invalid isolated step input or output"
            | "configuration violates developer schema" => {
                ApiError(StatusCode::UNPROCESSABLE_ENTITY, e)
            }
            "catalog resource not found" => ApiError(StatusCode::NOT_FOUND, e),
            "Studio access denied" => forbidden(),
            _ => ApiError(
                StatusCode::SERVICE_UNAVAILABLE,
                Error("Studio catalog unavailable".into()),
            ),
        })
}
type Reply = std::result::Result<Json<Value>, ApiError>;
async fn capabilities<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
) -> Reply {
    let a = access(&state, &headers)?;
    let linked_project = linked() || state.app.git_linked();
    let durable = !linked_project && state.app.supports_publication();
    Ok(Json(
        json!({"version":"v1","agent_tests":a.execute&&a.preview&&a.components.is_none(),"live_confirmation":true,"reviewed_deployment":a.publish&&a.components.is_none()&&state.app.deployment_enabled(),"viewer":a.caller.id(),"read":true,"edit":durable&&a.edit,"preview":durable&&a.preview,"publish":durable&&a.publish,"traces":a.traces && a.components.is_none(),"execute":a.execute,"managed":false,"source_sync":false,"linked":linked_project,"source_author":linked_project && a.edit && a.preview && a.components.is_none(),"full_catalog":a.components.is_none()}),
    ))
}
async fn deployment<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.publish || a.components.is_some() {
        return Err(forbidden());
    }
    query(move || state.app.deployment(&a.caller, None)).await
}
async fn activate<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(ticket): Json<agent360_application::releases::publication::Confirmation>,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.publish || a.components.is_some() {
        return Err(forbidden());
    }
    query(move || state.app.deployment(&a.caller, Some(ticket))).await
}
async fn application<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
) -> Reply {
    let viewer = access(&state, &headers)?;
    query(move||{
        let s=state.app.snapshot(None)?;
        let sources=if viewer.components.is_none(){state.app.source_manifest()?}else{None};
        let storage=sources.as_ref().and_then(|_|state.app.storage_readiness());
        Ok(json!({"serving":sources.as_ref().and_then(|_|state.app.serving_release()),"sources":sources,"storage":storage,"application":state.app.application_name(),"build":option_env!("AGENT360_BUILD_DIGEST"),"workspace":state.app.workspace(),"release":s.release,"generation":s.generation}))
    }).await
}
#[derive(Deserialize, Default)]
struct Page {
    offset: Option<usize>,
    limit: Option<usize>,
}
#[derive(Deserialize)]
struct RegistryQuery {
    key: Option<String>,
}

async fn services<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
) -> Reply {
    let a = access(&state, &headers)?;
    query(move || {
        use agent360_application::DiscoveryScope;
        state.app.services_overview(
            a.components
                .as_ref()
                .map_or(DiscoveryScope::All, DiscoveryScope::Only),
            a.edit && a.preview && a.publish,
        )
    })
    .await
}
async fn review_access<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(review): Json<agent360_application::services::PolicyReview>,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.edit || !a.preview || !a.publish || a.components.is_some() {
        return Err(forbidden());
    }
    query(move || state.app.preview_policy(&review)).await
}
async fn definitions<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    axum::extract::Query(request): axum::extract::Query<agent360_application::inventory::Browse>,
) -> Reply {
    let viewer = access(&state, &headers)?;
    query(move || {
        use agent360_application::DiscoveryScope;
        let scope = viewer
            .components
            .as_ref()
            .map_or(DiscoveryScope::All, DiscoveryScope::Only);
        state.app.browse_registry(scope, false, &request)
    })
    .await
}

async fn registry<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    axum::extract::Query(request): axum::extract::Query<RegistryQuery>,
) -> Reply {
    use agent360_application::DiscoveryScope;
    let viewer = access(&state, &headers)?;
    query(move || {
        let scope = viewer
            .components
            .as_ref()
            .map_or(DiscoveryScope::All, DiscoveryScope::Only);
        let registry = state.app.registry(scope);
        match request.key {
            Some(key) => Ok(json!({"component":registry.resolve(&key)?})),
            None => Ok(json!({"components":registry.list().collect::<Vec<_>>()})),
        }
    })
    .await
}

async fn list<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    axum::extract::Query(page): axum::extract::Query<Page>,
) -> Reply {
    let a = access(&state, &headers)?;
    query(move || {
        let s = state.app.snapshot(None)?;
        let rows: Vec<_> = s
            .components
            .into_iter()
            .filter(|(k, d)| {
                !matches!(d.kind.as_str(), "surface-option" | "step-schema") && a.allows_config(&state.app,k)
            })
            .map(|(key, d)| {
                let mut item = json!({"key":key,"kind":d.kind,"id":d.id});
                if d.kind == "trigger" {
                    item["triggerKind"] = d.config["kind"].clone();
                    if d.config["kind"] == "webhook" {
                        item["path"] = json!(constants::WEBHOOK_ROUTE);
                        item["auth"] = json!(state.identity.webhook_auth_method());
                    }
                }
                if d.kind == "route" {
                    item["references"] = json!(
                        d.references
                            .iter()
                            .filter(|k| a.permits(k))
                            .collect::<Vec<_>>()
                    );
                }
                if d.kind == "step"
                    && let Ok([workflow, node]) = serde_json::from_str::<[String; 2]>(&d.id)
                    && let Ok(graph) = state.app.workflow(&workflow)
                    && let Some(step) = graph.nodes.get(&node)
                    && let Some(id) = step.task.definition_id()
                {
                    item["definition"] = json!(id); if agent360_application::messaging::builtin(step).is_some()||agent360_application::control(step).is_some(){item["origin"]=json!("sdk");}
                    item["version"] = json!(step.version);
                }
                if d.kind == "agent" {
                    item["internal"] = d.config["internal"].clone();
                    item["name"] = d.config["name"].clone();
                }
                item
            })
            .collect();
        let total = rows.len();
        let components = rows
            .into_iter()
            .skip(page.offset.unwrap_or(0))
            .take(page.limit.unwrap_or(100).clamp(1, 200))
            .collect::<Vec<_>>();
        Ok(json!({"generation":s.generation,"total":total,"components":components,"builtins":if a.components.is_none(){state.app.messaging_definitions().into_iter().chain(agent360_application::control_definitions()).chain(agent360_application::boundary_definitions()).collect::<Vec<_>>()}else{vec![]}}))
    })
    .await
}
fn transitions(
    next: &agent360_application::Transition,
    visible: impl Fn(&str) -> bool,
) -> (&'static str, Vec<serde_json::Value>, Option<&str>) {
    use agent360_application::Transition;
    let mut edges = Vec::new();
    let mut edge = |to: &str, label: &str| {
        if visible(to) {
            edges.push(json!({"to":to,"label":label}));
        }
    };
    let mut merge = None;
    let mode = match next {
        Transition::ForEach(plan) => {
            edge(&plan.body, "Each item");
            merge = visible(&plan.join).then_some(plan.join.as_str());
            "for_each"
        }
        Transition::End => "end",
        Transition::Next(id) => {
            edge(id, "");
            "next"
        }
        Transition::Route { allowed, .. } => {
            for id in allowed {
                edge(id, id);
            }
            "route"
        }
        Transition::Parallel { branches, join } => {
            for (label, id) in branches {
                edge(id, label);
            }
            merge = visible(join).then_some(join.as_str());
            "parallel"
        }
    };
    (mode, edges, merge)
}

fn isolated<S: RunStore>(
    app: &Application<'_, S>,
    a: &StudioAccess,
    id: &str,
) -> Option<agent360_core::IsolatedHandler> {
    let [workflow, step]: [String; 2] = serde_json::from_str(id).ok()?;
    if !a.execute
        || !a.permits(&format!("workflow/{workflow}"))
        || !a.permits(&format!("step/{id}"))
    {
        return None;
    }
    let node = app.workflow(&workflow).ok()?.nodes.get(&step)?;
    if node.effect != agent360_application::Effect::Pure
        || node.reviewer.is_some()
        || !node.task.references().is_empty()
    {
        return None;
    }
    node.task.isolated_handler()
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepTest {
    id: String,
    input: Value,
}
#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct ComponentTest {
    key: String,
    input: Value,
    base: i64,
}
async fn test_component<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(test): Json<ComponentTest>,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.execute || a.components.is_some() || state.app.studio_test_input(&test.key).is_none() {
        return Err(forbidden());
    }
    if !test.key.starts_with("workflow/") {
        playground::verify_live(&state, &headers, &a, "component-test", json!(test)).await?;
    }
    query(move || {
        if test.input.to_string().len() > 16384 {
            return Err(Error("component test failed".into()));
        }
        let report = state
            .app
            .studio_test_report(&test.key, test.input, test.base)
            .map_err(|e| match e.0.as_str() {
                "catalog generation conflict" => e,
                msg if msg.starts_with("Step schema ") || msg.starts_with("Agent schema ") => e,
                _ => Error("component test failed".into()),
            })?;
        if report["output"].to_string().len() > 65536 || report.to_string().len() > 1_048_576 {
            return Err(Error("component test failed".into()));
        }
        Ok(report)
    })
    .await
}
async fn test_step<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(test): Json<StepTest>,
) -> Reply {
    let a = access(&state, &headers)?;
    let handler = isolated(&state.app, &a, &test.id).ok_or_else(forbidden)?;
    query(move || {
        if test.input.to_string().len() > 16384 {
            return Err(invalid_step());
        }
        let [flow, node]: [String; 2] =
            serde_json::from_str(&test.id).map_err(|_| invalid_step())?;
        let snapshot = state.app.snapshot(None)?;
        state
            .app
            .check_step(&snapshot, &flow, &node, "input_schema", &test.input)?;
        let registration = &state.app.workflow(&flow)?.nodes[&node];
        let contracts = registration.task.isolated_contracts();
        if let Some((input, _)) = contracts {
            input.validate(&test.input).map_err(|_| invalid_step())?;
        }
        let output = handler(test.input).map_err(|_| invalid_step())?;
        if let Some((_, contract)) = contracts {
            contract.validate(&output).map_err(|_| invalid_step())?;
        }
        registration
            .output
            .validate(&output)
            .map_err(|_| invalid_step())?;
        state
            .app
            .check_step(&snapshot, &flow, &node, "output_schema", &output)?;
        if output.to_string().len() > 65536 {
            return Err(invalid_step());
        }
        Ok(json!({"output":output}))
    })
    .await
}
fn invalid_step() -> Error {
    Error("invalid isolated step input or output".into())
}
async fn detail<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
) -> Reply {
    let a = access(&state, &headers)?;
    let key = format!("{kind}/{id}");
    if !a.allows_config(&state.app, &key) {
        return Err(forbidden());
    }
    query(move || {
        let mut s = state.app.snapshot(None)?;
        let mut d = s
            .components
            .remove(&key)
            .ok_or_else(|| Error("catalog resource not found".into()))?;
        d.references.retain(|r| a.permits(r));
        let mut destinations = Vec::new();
        if d.kind == "agent" {
            for (id, entry) in &s.components {
                if !matches!(entry.kind.as_str(), "surface-option" | "binding") || !a.permits(id) {
                    continue;
                }
                let Ok([agent, surface]) = serde_json::from_str::<[String; 2]>(&entry.id) else {
                    continue;
                };
                if agent != d.id || !a.permits(&format!("surface/{surface}")) {
                    continue;
                }
                let attached = entry.kind == "binding";
                if !attached && (!entry.config["destination"].is_null() || !a.edit) {
                    continue;
                }
                // Added bindings are a projection. Mutate their persisted option revision.
                let option = format!("surface-option/{}", entry.id);
                let source = if s.components.contains_key(&option) {
                    &option
                } else {
                    id
                };
                destinations.push(json!({
                    "name":surface, "key":source, "attached":attached,
                    "enabled":entry.config["enabled"]==true
                }));
            }
        }
        // Derive edges from the executable graph without serializing tasks or router closures.
        // Only project nodes and links visible to this operator.
        let graph = if d.kind == "workflow" {
            let workflow = state.app.configured_graph(state.app.workflow(&d.id)?,&s)?;
            let visible = |id: &str| a.allows_config(&state.app,&format!("step/{}", json!([d.id, id])));
            let mut nodes = Vec::new();
            for node in workflow.nodes.values().filter(|n| visible(&n.id)) {
                let step = format!("step/{}", json!([d.id, node.id]));
                let Some(descriptor) = s.components.get(&step) else { continue };
                let targets: Vec<_> = descriptor.references.iter().filter(|r| a.permits(r)).collect();
                let (mode, edges, merge) = transitions(&node.next, visible);
                let edges = if let Some(c) = agent360_application::control(node).filter(|_| mode == "route") {
                    c.edges().into_iter().filter(|(id,_)| visible(id))
                        .map(|(to,label)| json!({"to":to,"label":label})).collect()
                } else { edges };
                let iteration=if let agent360_application::Transition::ForEach(plan)=&node.next{Some(json!({"items":plan.items,"concurrency":plan.concurrency,"collect_errors":plan.collect_errors}))}else{None};
                let repeat_limit = node.task.repeat_limit()
                    .filter(|(body, _)| edges.len() == 2 && visible(body))
                    .map(|(_, limit)| limit);
                nodes.push(json!({"repeat_limit":repeat_limit,"builtin":agent360_application::messaging::builtin(node).is_some()||agent360_application::control(node).is_some(),"effect":node.effect,"reply":agent360_application::messaging::builtin(node).is_some_and(|t|t.kind.reply()),"iteration":iteration,"id":node.id,"key":step,"targets":targets,"mode":mode,"edges":edges,"join":merge,"approval":node.reviewer.is_some()}));
            }
            let mut entries=vec![];
            for (key,route) in &s.components{
                if route.kind!="route"||!a.permits(key)||!route.references.contains(&d.key()){continue}
                for trigger in route.references.iter().filter(|r|r.starts_with("trigger/")&&a.permits(r)){
                    let Some(t)=s.components.get(trigger) else{continue};
                    match t.config["kind"].as_str(){
                        Some("webhook")=>entries.push(json!({"kind":"webhook","name":t.id,"path":constants::WEBHOOK_ROUTE,"auth":state.identity.webhook_auth_method()})),
                        Some("cron")=>entries.push(json!({"kind":"cron","name":t.id,"value":t.config["expression"]})),
                        _=>{}
                    }
                }
            }
            let boundaries = workflow.boundaries().visible(|id| {
                visible(id) && s.components.contains_key(&format!("step/{}", json!([d.id, id])))
            });
            Some(json!({
                "start":boundaries.entry, "boundaries":boundaries,
                "nodes":nodes, "entries":entries
            }))
        } else {None};
        let step_schema=if d.kind=="step"&&d.config.get("control").is_none(){
 state.app.step_schema_key(&d.id).filter(|k|a.allows_config(&state.app,k)).and_then(|k|s.components.get(&k))
 }else{None};
        let testable=d.kind=="step"&&isolated(&state.app,&a,&d.id).is_some();
        let model_key=format!("model/{}",d.id);
        let model=if d.kind=="agent" && a.permits(&model_key){
            s.components.get(&model_key).and_then(|m|m.config["model"].as_str())
        }else{None};
        let choices=if model.is_some(){state.app.studio_models(&d.id)}else{vec![]};
        let defaults=state.app.source_configuration(&key);
        Ok(json!({
            "tool_description":if d.kind=="agent-tool" && d.references.iter().any(|r|r.starts_with("tool/") && s.components.contains_key(r)) {state.app.assignment_description(&d.id)}else{None},
            "tool_output_schema":if d.kind=="tool"{d.config.get("output")}else{None},
            "test_input":if a.execute&&a.components.is_none(){state.app.studio_test_input(&key)}else{None},"step_schema":step_schema,"testable":testable,"choices":choices,"profiles":model.map(|_|state.app.model_profiles(&d.id)),"model":model,"graph":graph,"generation":s.generation,"component":d,"destinations":destinations,
            "reviewed": if a.components.is_none(){state.app.reviewed_values(&key)?}else{Value::Null},
            "source_default":state.app.source_default(&key),"default":defaults
        }))
    })
    .await
}
async fn agent_versions<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Path(agent): Path<String>,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.permits(&format!("agent/{agent}")) {
        return Err(forbidden());
    }
    query(move||{
        let mut versions=vec![];
        if state.app.supports_history(){
            let mut previous=None;
            for snapshot in state.app.agent_history(&agent)?.into_iter().rev(){
                let complete=snapshot.components.keys().all(|k|a.permits(k));
                let config:std::collections::BTreeMap<_,_>=snapshot.components.into_iter().filter(|(k,_)|a.permits(k)).map(|(key,d)|(key,d.config)).collect();
                if previous.as_ref()==Some(&config){continue}
                versions.push(json!({"generation":snapshot.generation,"release":snapshot.release,"config":config,"complete":complete}));
                previous=Some(config);
            }
        }
        if a.components.is_none() {
            let generations: Vec<_> = versions.iter().filter_map(|v|v["generation"].as_i64()).collect();
            if let Ok(publications) = state.app.studio_publications(&a.caller,&generations) {
                for version in &mut versions {
                    if let Some(info) = version["generation"].as_i64().and_then(|g|publications.get(&g)) {
                        version["published_ms"]=json!(info.published_ms);
                        version["published_by_viewer"]=json!(info.by_viewer);
                    }
                }
            }
        }
        versions.reverse();
        Ok(json!({"versions":versions}))
    }).await
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Restore {
    base: i64,
    source: i64,
}
async fn restore_agent<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Path(agent): Path<String>,
    Json(input): Json<Restore>,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.edit
        || !a.preview
        || !a.publish
        || !a.permits(&format!("agent/{agent}"))
        || (linked() || !state.app.supports_publication())
    {
        return Err(forbidden());
    }
    query(move || {
        let restored =
            state
                .app
                .restore_agent(&a.caller, &agent, input.base, input.source, |k| {
                    a.permits(k)
                })?;
        Ok(json!({"generation":restored.generation}))
    })
    .await
}
async fn history<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
) -> Reply {
    let a = access(&state, &headers)?;
    let key = format!("{kind}/{id}");
    if !a.allows_config(&state.app, &key) {
        return Err(forbidden());
    }
    query(move || {
        let mut versions = if state.app.supports_history() {
            state.app.component_history(&key)?
        } else {
            vec![]
        };
        for v in &mut versions {
            if let Some(refs) = v["descriptor"]["references"].as_array_mut() {
                refs.retain(|r| r.as_str().is_some_and(|k| a.permits(k)))
            }
        }
        Ok(json!({"versions":versions}))
    })
    .await
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    base: i64,
    key: String,
    config: Value,
}
async fn save<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(input): Json<Edit>,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.edit
        || !a.allows_config(&state.app, &input.key)
        || (linked() || !state.app.supports_publication())
    {
        return Err(forbidden());
    }
    query(move || {
        Ok(json!(state.app.save_edit(
            &a.caller,
            input.base,
            input.key,
            input.config
        )?))
    })
    .await
}
async fn publish_many<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(ids): Json<Vec<String>>,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.publish || (linked() || !state.app.supports_publication()) {
        return Err(forbidden());
    }
    query(move || {
        let snapshot = state
            .app
            .publish_edits(&a.caller, &ids, |key| a.allows_config(&state.app, key))?;
        Ok(json!({"generation":snapshot.generation}))
    })
    .await
}
async fn action<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Path((id, action)): Path<(String, String)>,
) -> Reply {
    let a = access(&state, &headers)?;
    if (linked() || !state.app.supports_publication())
        || !match action.as_str() {
            "validate" => a.edit || a.publish,
            "preview" => a.preview,
            "publish" => a.publish,
            _ => false,
        }
    {
        return Err(forbidden());
    }
    query(move || {
        let d = state.app.get_edit(&id)?;
        if !a.allows_config(&state.app, &d.key) {
            return Err(Error("Studio access denied".into()));
        }
        state.app.validate_edit(d.base, &d.key, &d.config)?;
        match action.as_str() {
            "publish" => {
                Ok(json!({"generation":state.app.publish_edit(&a.caller,&id)?.generation}))
            }
            "preview" => state.app.preview_edit(&d),
            _ => Ok(json!({"valid":true})),
        }
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunSearch {
    source: Option<String>,
    offset: Option<usize>,
    limit: Option<usize>,
    agent: Option<String>,
    workflow: Option<String>,
    route: Option<String>,
    status: Option<String>,
    id: Option<String>,
    trace_id: Option<String>,
    since: Option<u64>,
    until: Option<u64>,
}
impl RunSearch {
    fn matches(&self, run: &Value) -> bool {
        if let Some(agent) = &self.agent
            && run["agent"] != agent.as_str()
            && !run["agents"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|id| id == agent.as_str()))
        {
            return false;
        }
        [
            ("source", &self.source),
            ("workflow", &self.workflow),
            ("status", &self.status),
            ("id", &self.id),
            ("trace_id", &self.trace_id),
        ]
        .into_iter()
        .all(|(field, value)| {
            value
                .as_ref()
                .is_none_or(|v| run[field].as_str() == Some(v.as_str()))
        }) && self
            .since
            .is_none_or(|start| run["created_ms"].as_u64().is_some_and(|t| t >= start))
            && self
                .until
                .is_none_or(|end| run["created_ms"].as_u64().is_some_and(|t| t < end))
    }
}
async fn harness_metrics<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.traces || a.components.is_some() {
        return Err(forbidden());
    }
    Ok(Json(crate::observability::victoria::dashboard().await))
}
async fn runs<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    axum::extract::Query(page): axum::extract::Query<RunSearch>,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.traces || a.components.is_some() {
        return Err(forbidden());
    }
    let Json(mut data) = query(move || {
        let offset = page.offset.unwrap_or(0);
        let limit = page.limit.unwrap_or(100).clamp(1, 200);
        let (mut runs, more) =
            state
                .app
                .studio_run_page(&a.caller, offset, limit, page.route.as_deref(), |r| {
                    page.matches(r)
                })?;
        crate::observability::diagnostics(&mut runs);
        let mut response = json!({"next":more.then(||offset.saturating_add(limit)),"runs":runs});
        if let Some(source) = page.source {
            response["applied_source"] = json!(source);
        }
        Ok(response)
    })
    .await?;
    crate::observability::victoria::page(&mut data).await;
    Ok(Json(data))
}
// Aggregate only the retained signals of the already authorized trace.
fn retained_metrics(signals: &[agent360_core::telemetry::Signal]) -> serde_json::Value {
    let mut groups = std::collections::BTreeMap::new();
    for s in signals {
        let (count, duration, exemplar) = groups
            .entry((s.operation, s.outcome, s.trigger))
            .or_insert((0u64, 0.0, None));
        *count += s.count;
        *duration += s.duration_seconds;
        if s.context.sampled && exemplar.is_none() {
            *exemplar = Some(&s.context.span_id);
        }
    }
    groups
        .into_iter()
        .map(
            |((operation, outcome, trigger), (count, duration, exemplar))| {
                let mut measurement = json!({
                    "operation":operation,"outcome":outcome,"trigger":trigger,
                    "count":count,"duration_seconds":duration
                });
                if let Some(span_id) = exemplar {
                    measurement["exemplar"] = json!({"span_id":span_id});
                }
                measurement
            },
        )
        .collect()
}
async fn history_stream<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> std::result::Result<axum::response::Response, ApiError> {
    let a = access(&state, &headers)?;
    if !a.traces || a.components.is_some() {
        return Err(forbidden());
    }
    let cursor = after(&headers);
    let app = state.app.clone();
    let viewer = a.caller.clone();
    let subscription = Operation::SubscribeRun(id.clone());
    let inspection = Operation::InspectRun(id.clone());
    app.authorize(&viewer, subscription.clone())?;
    let Json(events) = query(move || {
        state
            .app
            .inspect_run(&id, &a.caller)
            .map(|run| run.events)
            .map_err(|_| Error("catalog resource not found".into()))
    })
    .await?;
    let stream = events
        .into_iter()
        .filter(move |e| e.sequence > cursor)
        .take_while(move |_| {
            app.authorize(&viewer, subscription.clone()).is_ok()
                && app.authorize(&viewer, inspection.clone()).is_ok()
        })
        .map(|e| {
            Ok::<_, Infallible>(
                Event::default()
                    .id(e.sequence.to_string())
                    .event(constants::STREAM_STEP_EVENT)
                    .data(json!(e).to_string()),
            )
        });
    Ok(Sse::new(futures_util::stream::iter(stream)).into_response())
}
async fn exchange<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> std::result::Result<impl IntoResponse, ApiError> {
    let a = access(&state, &headers)?;
    if !a.traces || a.components.is_some() {
        return Err(forbidden());
    }
    let messages = query(move || state.app.studio_exchange(&a.caller, &id)).await?;
    Ok(([(header::CACHE_CONTROL, "private, no-store")], messages))
}
async fn trace<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.traces || a.components.is_some() {
        return Err(forbidden());
    }
    let Json(mut data)=query(move || {
        let (ctx, mut result) = state.app.studio_trace(&a.caller, &id)?;
        let mut signals = ctx
            .as_ref()
            .map(|c| crate::observability::recent(&c.trace_id))
            .unwrap_or_default();
        signals.sort_by_key(|s| s.started_ms);
        result["trace_id"] = json!(ctx.map(|c| c.trace_id));
        if result["execution"]["recorded"]["reviewed"]==true && let Some(generation)=result["generation"].as_i64() {
            result["pinned_settings"]=state.app.pinned_settings(generation).unwrap_or_else(|_|json!({"unavailable":true}));
        }
        if (!state.app.git_linked() || result["execution"]["recorded"]["release_id"].as_str().is_some_and(|id|state.app.serving_release().is_some_and(|p| p.release_id==id))) && let Some(generation) = result["generation"].as_i64()
            && let Ok(snapshot) = state.app.snapshot(Some(generation))
        {
            let workflow = result["workflow"].as_str().unwrap_or_default();
            let mut steps = serde_json::Map::new();
            for event in result["events"].as_array().into_iter().flatten() {
                let Some(path) = event["step"].as_str() else {
                    continue;
                };
                let Some((_, node)) = path
                    .rsplit('/')
                    .next()
                    .and_then(|part| part.split_once(':'))
                else {
                    continue;
                };
                let key = format!("step/{}", json!([workflow, node]));
                if let Some(descriptor) = snapshot.components.get(&key) {
                    steps.insert(
                        path.into(),
                        json!({
                            "version": descriptor.config["version"],
                            "references": descriptor.references,
                            "effect": descriptor.config["effect"]
                        }),
                    );
                }
            }
            result["steps"] = Value::Object(steps);
        }
        crate::observability::diagnostics(std::slice::from_mut(&mut result));
        result["metrics"] = retained_metrics(&signals);
        result["logs"] = signals
            .iter()
            .filter_map(|s| {
                let record = s.application_log()?;
                Some(json!({
                    "event":agent360_core::telemetry::vocabulary::event::APPLICATION,"message":record.message,"severity":record.severity,
                    "activity":s.activity,"duration_seconds":s.duration_seconds,
                    "time_ms":s.started_ms.saturating_add((s.duration_seconds * 1000.0) as u64),
                    "run_id":s.run_id, "span_id":s.context.span_id, "trace_id":s.context.trace_id,
                    "operation":s.operation, "outcome":s.outcome, "reason":s.reason, "trigger":s.trigger
                }))
            })
            .collect::<serde_json::Value>();
        result["spans"] = json!(signals);
        for (span,signal) in result["spans"].as_array_mut().into_iter().flatten().zip(&signals) {
            if let Some(reason) = signal.reason {
                span["events"]=json!([{"name":agent360_core::telemetry::vocabulary::event::DIAGNOSTIC,
                    "time_us":signal.started_ms.saturating_mul(1000).saturating_add((signal.duration_seconds*1e6) as u64),
                    "reason":reason}]);
            }
        }
        Ok(result)
    })
    .await?;
    let times = json!({"created_ms":data["created_ms"],"ended_ms":data["ended_ms"]});
    let (_, service_metrics) = tokio::join!(
        crate::observability::victoria::enrich(&mut data),
        crate::observability::victoria::run_metrics(&times)
    );
    data["service_metrics"] = service_metrics;
    if data["stores"]["spans"].as_u64().unwrap_or_default() > 0 {
        data["metrics"] = crate::observability::victoria::measurements(&data["spans"]);
    }
    Ok(Json(data))
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Turn {
    agent: String,
    text: String,
    thread: String,
    event: String,
}

async fn message_preview<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(content): Json<agent360_application::messaging::Content>,
) -> Reply {
    use agent360_application::messaging::{ReactWeb, Slack, preview};
    let a = access(&state, &headers)?;
    if a.components.is_some() {
        return Err(forbidden());
    }
    query(move || {
        Ok(json!({"web":preview(&content,&ReactWeb)?,"slack":preview(&content,&Slack).ok()}))
    })
    .await
}
async fn playground_action<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(action): Json<super::MessageAction>,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.execute || a.components.is_some() {
        return Err(forbidden());
    }
    playground::verify_live(&state, &headers, &a, "message-action", json!(action)).await?;
    query(move || {
        state.app.message_action(
            &a.caller,
            &state.settings.web_surface,
            &action.thread,
            &action.token,
        )?;
        Ok(json!({"accepted":true}))
    })
    .await
}
async fn playground<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(turn): Json<Turn>,
) -> Reply {
    let a = access(&state, &headers)?;
    if !a.execute || !a.permits(&format!("agent/{}", turn.agent)) {
        return Err(forbidden());
    }
    if [&turn.event, &turn.thread, &turn.text]
        .iter()
        .any(|v| v.trim().is_empty())
    {
        return Err(ApiError(
            StatusCode::UNPROCESSABLE_ENTITY,
            Error("empty playground turn".into()),
        ));
    }
    playground::verify_live(&state, &headers, &a, "playground", json!(turn)).await?;
    query(move || {
        let result = state.app.dispatch(
            IncomingEvent {
                trigger: state.settings.user_message_trigger,
                target: Some(turn.agent),
                event_id: turn.event,
                thread: Some(turn.thread),
                surface: Some(state.settings.web_surface),
                conversation: None,
                payload: json!(turn.text),
            },
            &a.caller,
            None,
        )?;
        Ok(json!({"id":result.run.id,"content":if result.run.context.explicit_reply{result.messages.iter().find(|m|m.author!=a.caller.id()).map(|m|m.content.clone())}else{result.run.output},"status":result.run.status}))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_intersects_agent_history_before_paging() {
        let mut query: RunSearch =
            serde_json::from_value(json!({"agent":"a","status":"Failed","since":5})).unwrap();
        let records = [
            json!({"agent":"a","created_ms":10,"status":"Failed","source":null}),
            json!({"agent":"b","created_ms":9,"status":"Failed","source":"Web"}),
            json!({"agent":"a","created_ms":8,"status":"Failed","source":"Web"}),
            json!({"agent":"a","created_ms":7,"status":"Succeeded","source":"Web"}),
            json!({"agents":["a"],"created_ms":6,"status":"Failed","source":"Web"}),
            json!({"agent":"a","created_ms":4,"status":"Failed","source":"Web"}),
        ];
        assert_eq!(records.iter().filter(|r| query.matches(r)).count(), 3);
        query.source = Some("Web".into());
        let mut matches = records.iter().filter(|r| query.matches(r));
        assert_eq!(matches.next(), Some(&records[2]));
        assert_eq!(matches.next(), Some(&records[4]));
        assert!(matches.next().is_none());
    }

    #[test]
    fn topology_filters_branch_labels_and_joins_without_running_routers() {
        use agent360_application::Transition;
        let fork = Transition::Parallel {
            branches: [
                ("public".into(), "one".into()),
                ("secret".into(), "two".into()),
            ]
            .into(),
            join: "merge".into(),
        };
        let (kind, edges, join) = transitions(&fork, |id| id == "one");
        assert_eq!(kind, "parallel");
        assert_eq!(edges, vec![json!({"to":"one","label":"public"})]);
        assert_eq!(join, None);
        assert_eq!(transitions(&fork, |_| true).2, Some("merge"));
        let route = Transition::Route {
            allowed: vec!["a".into(), "b".into()],
            select: std::sync::Arc::new(|_| panic!("executed router")),
        };
        assert_eq!(
            transitions(&route, |id| id == "b").1,
            vec![json!({"to":"b","label":"b"})]
        );
    }
    #[test]
    fn shared_schema_requires_every_registration_and_workflow() {
        let mut access = StudioAccess {
            caller: VerifiedCaller::new("editor").unwrap(),
            traces: false,
            execute: false,
            edit: true,
            preview: true,
            publish: true,
            components: Some(Default::default()),
        };
        let uses = [("a".into(), "one".into()), ("b".into(), "two".into())];
        for grant in [
            "workflow/a",
            r#"step/["a","one"]"#,
            "workflow/b",
            r#"step/["b","two"]"#,
        ] {
            assert!(!access.permits_registrations(&uses));
            access.components.as_mut().unwrap().insert(grant.into());
        }
        assert!(access.permits_registrations(&uses));
        assert!(!access.permits_registrations(&[]));
    }
    #[test]
    fn adding_a_surface_requires_access_to_both_endpoints_and_binding() {
        let mut access = StudioAccess {
            caller: VerifiedCaller::new("editor").unwrap(),
            traces: false,
            execute: false,
            edit: true,
            preview: true,
            publish: true,
            components: Some(Default::default()),
        };
        let key = r#"surface-option/["sales","web"]"#;
        for grant in ["agent/sales", "surface/web", r#"binding/["sales","web"]"#] {
            assert!(!access.permits(key));
            access.components.as_mut().unwrap().insert(grant.into());
        }
        assert!(access.permits(key));
        assert!(!access.permits(r#"surface-option/["sales","slack"]"#));
        assert!(!access.permits(r#"surface-option/["hr","web"]"#));
        assert!(!access.permits("surface-option/invalid"));
        assert!(!access.permits("model/sales"));
        access
            .components
            .as_mut()
            .unwrap()
            .insert("model/sales".into());
        assert!(access.permits("model/sales"));
        access.components.as_mut().unwrap().remove("agent/sales");
        assert!(!access.permits("model/sales"));
    }
}

#[test]
fn retained_measurements_group_only_bounded_dimensions() {
    use agent360_core::telemetry::{self, Signal, TraceContext};
    let sample = Signal {
        key_step: true,
        activity: None,
        workspace: None,
        reason: None,
        started_ms: 0,
        run_id: Some("private-run".into()),
        execution_id: None,
        trigger: None,
        link: None,
        context: TraceContext::fresh(),
        parent_span_id: None,
        operation: telemetry::TOOL,
        outcome: telemetry::SUCCESS,
        duration_seconds: 0.25,
        count_metric: telemetry::COUNT,
        duration_metric: telemetry::DURATION,
        count: 1,
    };
    let mut other = sample.clone();
    other.context = sample.context.child();
    other.run_id = Some("child".into());
    let mut sample = sample;
    sample.context.sampled = true;
    let with_exemplar = retained_metrics(std::slice::from_ref(&sample));
    assert_eq!(
        with_exemplar[0]["exemplar"]["span_id"],
        sample.context.span_id
    );
    sample.context.sampled = false;
    other.context.sampled = false;
    let measurements = retained_metrics(&[sample, other]);
    assert_eq!(
        measurements,
        json!([{"operation":telemetry::TOOL,"outcome":telemetry::SUCCESS,"trigger":null,"count":2,"duration_seconds":0.5}])
    );
}
