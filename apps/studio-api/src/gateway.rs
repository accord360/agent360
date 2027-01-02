mod sync;
use super::*;
use futures_util::StreamExt;
#[derive(Deserialize, Default, serde::Serialize)]
#[serde(deny_unknown_fields, default)]
pub(super) struct Input {
    key: Option<String>,
    id: Option<String>,
    base: Option<u64>,
    source: Option<u64>,
    config: Value,
    ticket: Option<String>,
    token: Option<String>,
}
pub(super) async fn bounded(mut res: reqwest::Response, max: usize) -> Result<Vec<u8>> {
    if !res.status().is_success() {
        return Err(if res.status().is_client_error() {
            res.status()
        } else {
            Code::BAD_GATEWAY
        });
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| OFFLINE)? {
        if bytes.len() + chunk.len() > max {
            return Err(Code::PAYLOAD_TOO_LARGE);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
fn segment(s: &str) -> Result<String> {
    if s.is_empty() || s.len() > 1024 || s == "." || s == ".." || s.contains(['\\', '\0']) {
        return Err(INVALID);
    }
    Ok(url::form_urlencoded::byte_serialize(s.as_bytes())
        .collect::<String>()
        .replace('+', "%20"))
}
impl Session {
    async fn fetch(
        &self,
        path: &str,
        body: Option<Value>,
        ticket: Option<&str>,
        cursor: Option<u64>,
    ) -> Result<reqwest::Response> {
        require(self.active())?;
        let url = format!("{}/v1/admin/{path}", self.host.base);
        let mut req = if let Some(b) = body {
            self.host.client.post(url).json(&b)
        } else {
            self.host.client.get(url)
        };
        if let Some(ticket) = ticket {
            req = req.header("x-studio-confirmation", ticket)
        }
        if let Some(c) = cursor {
            req = req.header("last-event-id", c)
        }
        if cursor.is_some() || path == "agent-tests/stream" {
            req = req.header("accept", "text/event-stream")
        }
        if matches!(path, "component-test" | "playground" | "agent-tests/stream") {
            req = req.timeout(Duration::from_secs(130));
        }
        let res = req
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|_| OFFLINE)?;
        if res.status() == EXPIRED {
            self.invalidate();
        }
        if !res.status().is_success() {
            return Err(if res.status().is_client_error() {
                res.status()
            } else {
                Code::BAD_GATEWAY
            });
        }
        Ok(res)
    }
    async fn call(&self, path: &str, body: Option<Value>, ticket: Option<&str>) -> Result<Value> {
        let response = self.fetch(path, body, ticket, None).await?;
        let data = bounded(response, 16 << 20).await?;
        require(self.active())?;
        serde_json::from_slice(&data).map_err(|_| Code::BAD_GATEWAY)
    }
    async fn get(&self, path: &str) -> Result<Value> {
        self.call(path, None, None).await
    }
    async fn stream(self: &Arc<Self>, config: Value) -> Result<Response> {
        let res = self
            .fetch("agent-tests/stream", Some(config), None, None)
            .await?;
        require(
            res.headers()
                .get("content-type")
                .and_then(|h| h.to_str().ok())
                .is_some_and(|s| s.starts_with("text/event-stream")),
        )?;
        let mut closed = self.stop.subscribe();
        let session = self.clone();
        let stop = async move {
            while session.active() {
                tokio::select! {
                _=closed.changed()=>break,
                _=tokio::time::sleep_until(session.until.into())=>break,
                _=tokio::time::sleep(Duration::from_secs(5))=>{
                let Ok(rights)=session.authorize().await else{break;};
                if !session.host.cfg.application.is_empty()&&session.binding().await.is_err(){break;}
                if rights["viewer"]!=session.actor||rights["agent_tests"]!=true{break}
                }
                }
            }
        };
        let stream = res.bytes_stream().take_until(stop);
        Ok((
            [
                (header::CONTENT_TYPE, "text/event-stream"),
                (header::HeaderName::from_static("x-accel-buffering"), "no"),
            ],
            Body::from_stream(stream),
        )
            .into_response())
    }
    async fn events(&self, path: &str, cursor: u64) -> Result<Value> {
        let bytes = bounded(self.fetch(path, None, None, Some(cursor)).await?, 4 << 20).await?;
        let text = String::from_utf8(bytes)
            .map_err(|_| OFFLINE)?
            .replace("\r\n", "\n");
        let mut entries = vec![];
        for frame in text.split("\n\n") {
            let data = frame
                .lines()
                .filter_map(|l| l.strip_prefix("data:"))
                .collect::<Vec<_>>()
                .join("\n");
            if !data.is_empty() {
                entries.push(serde_json::from_str(&data).map_err(|_| OFFLINE)?);
            }
        }
        Ok(Value::Array(entries))
    }
    async fn catalog(
        &self,
        sid: &str,
        mut rights: Value,
        mut app: Value,
        action: &str,
        input: &Input,
        expires: u64,
    ) -> Result<Value> {
        let host = &self.host;
        let cfg = &host.cfg;
        if rights["managed"] == true && rights["authoring"] == true && rights["deployment"] == true
        {
            require(action == "catalog")?;
            return Ok(json!({"projects":self.get("projects").await?,"server":cfg.public}));
        }
        app["server"] = json!(cfg.public);
        let mut items = Vec::new();
        let mut builtins = vec![];
        loop {
            let page = self
                .get(&format!("components?limit=200&offset={}", items.len()))
                .await?;
            if page["generation"] != app["generation"] {
                return Err(STALE);
            }
            if items.is_empty() {
                for b in page["builtins"].as_array().into_iter().flatten() {
                    let id = b["id"].as_str().ok_or(OFFLINE)?;
                    builtins.push(
                        json!({"kind":"builtin","id":id,"key":format!("builtin/{id}"),"builtin":b}),
                    );
                }
            }
            let rows = page["components"].as_array().ok_or(OFFLINE)?;
            items.extend(rows.iter().cloned());
            if items.len() > 20000 {
                return Err(OFFLINE);
            }
            if rows.is_empty() || items.len() >= page["total"].as_u64().ok_or(OFFLINE)? as usize {
                break;
            }
        }
        rights["source_sync"] = json!(self.development(&rights));
        rights.as_object_mut().ok_or(OFFLINE)?.remove("checkout");
        let linked = rights["linked"] == true;
        let workspace = cfg.selection.is_some();
        let allowed = linked
            && rights["full_catalog"] == true
            && rights["read"] == true
            && rights["managed"] != true
            && host.local()
            && app["workspace"]["tenant"] == "local"
            && app["workspace"]["environment"] == "development";
        if linked || workspace || cfg.writer.is_some() {
            for k in ["publish", "edit", "preview"] {
                rights[k] = json!(false);
            }
            rights["linked"] = json!(true);
        }
        if let Some(socket) = &cfg.writer
            && allowed
        {
            let actor = json!({"actor":self.actor,"session":sid,"tenant":"local","project":app["workspace"]["project"],"application":app["application"],"environment":"development","author":rights["source_author"]==true,"sources":app["sources"],"generation":app["generation"],"revision":cfg.revision});
            let req = json!({"caller":actor,"request":{"action":if action=="catalog"{"git-status"}else{action},"key":input.key,"ticket":input.ticket,"config":input.config}});
            let reply = connector::exchange(socket, req).await;
            if action != "catalog" {
                return reply;
            }
            if let Ok(status) = reply {
                rights["checkout"] = status;
                rights["checkoutExpires"] = json!(expires);
            }
        }
        require(action == "catalog")?;
        Ok(json!({"app":app,"items":items,"builtins":builtins,"rights":rights}))
    }
}
fn runs(i: &Input) -> Result<String> {
    let mut q = url::form_urlencoded::Serializer::new(String::new());
    q.append_pair("offset", &i.base.unwrap_or_default().to_string())
        .append_pair("limit", if i.key.is_some() { "15" } else { "200" });
    if let Some(k) = &i.key {
        let (kind, id) = k.split_once('/').ok_or(INVALID)?;
        require(matches!(kind, "agent" | "route" | "workflow") && !id.is_empty())?;
        q.append_pair(kind, id);
        if kind == "route" {
            q.append_pair(
                "workflow",
                i.id.as_deref().filter(|s| !s.is_empty()).ok_or(INVALID)?,
            );
        }
        for field in ["id", "status", "source"] {
            if let Some(v) = i.config[field].as_str().filter(|v| !v.is_empty()) {
                q.append_pair(field, v.trim());
            }
        }
        if let Some(t) = i.config["since"].as_u64() {
            q.append_pair("since", &t.to_string());
        }
    }
    Ok(format!("runs?{}", q.finish()))
}
async fn surface(s: &Session, i: &Input) -> Result<Value> {
    let c = &i.config;
    let op = c["action"].as_str().ok_or(INVALID)?;
    let agent = segment(i.key.as_deref().ok_or(INVALID)?)?;
    let id = segment(i.id.as_deref().ok_or(INVALID)?)?;
    let mut req = json!({"action":op,"base":i.base.ok_or(INVALID)?});
    let local = s.host.local() && (s.host.cfg.socket.is_some() || s.host.cfg.selection.is_none());
    let keys: &[&str] = match op {
        "manifest" => &["mode", "origin"],
        "verify" if local => &["mode", "origin", "bot_token", "secret"],
        "save" if local => &[
            "mode",
            "origin",
            "bot_token",
            "secret",
            "revision",
            "team",
            "user",
        ],
        "watch-dm" => &["check_id"],
        "details" | "test" | "begin-dm" => &[],
        _ => return Err(DENIED),
    };
    for &k in keys {
        if let Some(v) = c.get(k) {
            req[k] = v.clone()
        }
    }
    let data = s
        .call(&format!("agents/{agent}/surfaces/{id}"), Some(req), None)
        .await?;
    let mut out = json!({});
    for k in ["kind", "enabled", "ready", "can_test"] {
        out[k] = data[k].clone()
    }
    match data["kind"].as_str() {
        Some("web") => {
            let endpoint = format!("{}/v1/agents/{agent}/chat", s.host.cfg.public);
            out["stream"] = json!(format!("{endpoint}/stream"));
            out["endpoint"] = json!(endpoint);
        }
        Some("slack") => {
            out["can_save"] = json!(local && data["can_save"] == true);
            for k in [
                "transport",
                "host_mode",
                "origin",
                "saved_mode",
                "saved_origin",
                "revision",
                "pending",
                "team",
                "user",
            ] {
                out[k] = data[k].clone()
            }
            if op == "manifest" {
                out["manifest"] = data["manifest"].clone()
            }
            if op == "begin-dm" {
                for k in ["prompt", "check_id", "callback"] {
                    out[k] = data[k].clone()
                }
            }
            if matches!(op, "begin-dm" | "watch-dm") {
                out["stage"] = data["stage"].clone()
            }
        }
        _ => return Err(Code::NOT_FOUND),
    }
    Ok(out)
}

pub(super) const ACTIONS: &[&str] = &[
    "git-open",
    "git-save",
    "git-review",
    "git-apply",
    "git-discard",
    "git-status",
    "connections",
    "definitions",
    "services",
    "service-preview",
    "managed",
    "source-files",
    "source-review",
    "source-save",
    "sync-preview",
    "sync-apply",
    "test-component",
    "test-step",
    "schedule-list",
    "schedule-status",
    "schedule-history",
    "run-exchange",
    "run-events",
    "trace",
    "harness-metrics",
    "runs",
    "search-runs",
    "message-preview",
    "message-action",
    "agent-tests",
    "test-stream",
    "playground",
    "connect",
    "disconnect",
    "catalog",
    "detail",
    "agent-surface",
    "save",
    "release-plan",
    "release-activate",
    "publish",
    "preview",
    "agent-history",
    "restore-agent",
    "history",
    "validate",
];
const COOKIE: &str = "agent360-session";
impl Studio {
    pub(super) fn session(&self, h: &HeaderMap) -> Result<Arc<Session>> {
        let id = cookie(h, COOKIE).ok_or(EXPIRED)?;
        self.sessions
            .lock()
            .unwrap()
            .get(id)
            .filter(|s| s.active())
            .cloned()
            .ok_or(EXPIRED)
    }
    async fn connect(&self, i: Input) -> Result<Response> {
        let host = self
            .targets
            .get(i.key.as_deref().unwrap_or("default"))
            .cloned()
            .ok_or(DENIED)?;
        let token = i
            .token
            .filter(|t| !t.is_empty() && t.len() <= 8192 && t.bytes().all(|b| b.is_ascii_graphic()))
            .ok_or(EXPIRED)?;
        require(host.granted())?;
        let mut s = Session {
            host,
            token,
            actor: String::new(),
            until: Instant::now() + Duration::from_secs(3600),
            stop: tokio::sync::watch::channel(false).0,
        };
        let rights = s.get("capabilities").await?;
        require(rights["version"] == "v1" && rights["read"] == true)?;
        s.actor = rights["viewer"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or(DENIED)?
            .to_owned();
        if !s.host.cfg.application.is_empty() {
            s.host.verify(&s.get("application").await?)?;
        }
        let mut sessions = self.sessions.lock().unwrap();
        sessions.retain(|_, s| s.active());
        if sessions.len() >= 256 {
            return Err(Code::TOO_MANY_REQUESTS);
        }
        let id = random();
        sessions.insert(id.clone(), Arc::new(s));
        let mut r = Json(rights).into_response();
        self.set_cookie(&mut r, COOKIE, &id, 3600);
        Ok(r)
    }
}
impl Session {
    async fn authorize(&self) -> Result<Value> {
        if !self.host.granted() {
            self.invalidate();
            return Err(DENIED);
        }
        let rights = self.get("capabilities").await?;
        if rights["version"] != "v1" || rights["viewer"] != self.actor || rights["read"] != true {
            self.invalidate();
            return Err(DENIED);
        }
        Ok(rights)
    }
    async fn binding(&self) -> Result<Value> {
        let data = self.get("application").await?;
        if self.host.verify(&data).is_err() {
            self.invalidate();
            return Err(STALE);
        }
        Ok(data)
    }
}
pub(super) async fn execute(app: &App, h: &HeaderMap, action: &str, i: Input) -> Result<Response> {
    if !ACTIONS.contains(&action) {
        return Err(Code::NOT_FOUND);
    }
    if action != "connect" && i.token.is_some() {
        return Err(INVALID);
    }
    let sid = cookie(h, COOKIE).unwrap_or_default();
    match action {
        "connections" => {
            return Ok(Json(
                app.targets
                    .iter()
                    .map(|(key, host)| {
                        let cfg = &host.cfg;
                        let name = if !cfg.directory.is_empty() {
                            format!("{key} · {}", cfg.directory)
                        } else {
                            var("AGENT360_STUDIO_LABEL")
                                .filter(|_| key == "default")
                                .unwrap_or_else(|| format!("{key} · {}", cfg.public))
                        };
                        json!({"key":key,"name":name,"project":!cfg.directory.is_empty()})
                    })
                    .collect::<Vec<_>>(),
            )
            .into_response());
        }
        "connect" | "disconnect" => {
            app.drop_session(sid);
            app.sources.clear(h);
            let mut r = if action == "connect" {
                app.connect(i).await?
            } else {
                let mut out = Json(json!({})).into_response();
                app.set_cookie(&mut out, COOKIE, "", 0);
                out
            };
            app.set_cookie(&mut r, "agent360-source", "", 0);
            return Ok(r);
        }
        _ => (),
    }
    let s = app.session(h)?;
    let rights = s.authorize().await?;
    let linked =
        rights["linked"] == true || s.host.cfg.writer.is_some() || s.host.cfg.selection.is_some();
    let catalog = action == "catalog" || action.starts_with("git-");
    let application = if !s.host.cfg.application.is_empty() || catalog && rights["managed"] != true
    {
        s.binding().await?
    } else {
        Value::Null
    };
    let key = i.key.as_deref().unwrap_or("");
    let id = || segment(i.id.as_deref().unwrap_or(""));
    let ticket = i
        .ticket
        .as_deref()
        .filter(|t| !t.is_empty() && t.len() <= 8192);
    if (matches!(action, "message-action" | "playground")
        || action == "test-component" && !key.starts_with("workflow/"))
        && (ticket.is_none() || rights["live_confirmation"] != true)
    {
        return Err(Code::PRECONDITION_REQUIRED);
    }
    if linked
        && matches!(
            action,
            "save" | "publish" | "preview" | "validate" | "restore-agent" | "service-preview"
        )
    {
        return Err(DENIED);
    }
    let result = match action {
        "source-files" | "source-review" | "source-save" | "sync-preview" | "sync-apply" => {
            require(!linked && s.development(&rights))?;
            s.sync(sid, action, &i, &application).await?
        }
        _ if catalog => {
            s.catalog(
                sid,
                rights,
                application,
                action,
                &i,
                now()
                    + s.until
                        .saturating_duration_since(Instant::now())
                        .as_millis() as u64,
            )
            .await?
        }
        "test-component" => {
            s.call(
                "component-test",
                Some(json!({"key":key,"base":i.base,"input":i.config["input"]})),
                ticket,
            )
            .await?
        }
        "test-step" => {
            s.call(
                "step-test",
                Some(json!({"id":i.id,"input":i.config["input"]})),
                None,
            )
            .await?
        }
        "schedule-list" => s.get("schedules").await?,
        "schedule-history" => {
            s.get(&format!(
                "schedules/{}?offset={}",
                id()?,
                i.base.unwrap_or_default()
            ))
            .await?
        }
        "schedule-status" => {
            s.call(
                &format!("schedules/{}", id()?),
                Some(json!({"paused":i.config["paused"].as_bool().ok_or(INVALID)?})),
                None,
            )
            .await?
        }
        "run-exchange" => {
            require(rights["traces"] == true)?;
            s.get(&format!("runs/{}/exchange", id()?)).await?
        }
        "run-events" => {
            s.events(
                &format!("runs/{}/events", id()?),
                i.base.unwrap_or_default(),
            )
            .await?
        }
        "trace" => {
            require(rights["traces"] == true)?;
            s.get(&format!("runs/{}/trace", id()?)).await?
        }
        "services" | "harness-metrics" => s.get(action).await?,
        "runs" => s.get(&runs(&i)?).await?,
        "search-runs" => {
            require(rights["traces"] == true)?;
            s.call("runs/search", Some(i.config), None).await?
        }
        "message-preview" => {
            s.call(action, Some(i.config["content"].clone()), None)
                .await?
        }
        "agent-tests" | "test-stream" => {
            require(rights["agent_tests"] == true)?;
            if action == "test-stream" {
                return s.stream(i.config).await;
            }
            s.call(action, Some(i.config), None).await?
        }
        "playground" | "message-action" => s.call(action, Some(i.config), ticket).await?,
        "definitions" => {
            let mut p = "definitions?limit=75".to_owned();
            if !key.is_empty() {
                p.push_str(&format!("&key={}", segment(key)?))
            }
            if let Some(c) = i.config["cursor"].as_str().filter(|s| !s.is_empty()) {
                p.push_str(&format!("&cursor={}", segment(c)?))
            }
            s.get(&p).await?
        }
        "service-preview" => {
            require(
                ["edit", "preview", "publish", "full_catalog"]
                    .iter()
                    .all(|k| rights[*k] == true),
            )?;
            s.call("services", Some(i.config), None).await?
        }
        "managed" => {
            require(
                rights["managed"] == true
                    && rights["authoring"] == true
                    && rights["deployment"] == true
                    && matches!(
                        key.strip_prefix("projects/"),
                        Some(
                            "create"
                                | "agent"
                                | "workflow"
                                | "preview"
                                | "publish"
                                | "deploy"
                                | "rollback"
                                | "status"
                                | "runs"
                                | "trace"
                        )
                    ),
            )?;
            s.call(key, Some(i.config), None).await?
        }
        "agent-surface" => surface(&s, &i).await?,
        "detail" | "history" => {
            let (kind, k) = key.split_once('/').ok_or(INVALID)?;
            let mut d = s
                .get(&format!(
                    "components/{}/{}{}",
                    segment(kind)?,
                    segment(k)?,
                    if action == "history" { "/versions" } else { "" }
                ))
                .await?;
            if let Some(entries) = d
                .pointer_mut("/graph/entries")
                .and_then(Value::as_array_mut)
            {
                for e in entries {
                    if e["path"] == "/v1/webhooks/{trigger}" {
                        e["url"] = json!(format!(
                            "{}/v1/webhooks/{}",
                            s.host.cfg.public,
                            segment(e["name"].as_str().ok_or(INVALID)?)?
                        ))
                    }
                }
            }
            d
        }
        "agent-history" => s.get(&format!("agents/{}/versions", id()?)).await?,
        "restore-agent" => {
            s.call(
                &format!("agents/{}/restore", id()?),
                Some(json!({"base":i.base,"source":i.source})),
                None,
            )
            .await?
        }
        "release-plan" | "release-activate" => {
            require(rights["reviewed_deployment"] == true && rights["full_catalog"] == true)?;
            s.call(
                "deployment",
                (action == "release-activate").then_some(i.config),
                None,
            )
            .await?
        }
        "save" => {
            s.call(
                "drafts",
                Some(json!({"key":key,"base":i.base,"config":i.config})),
                None,
            )
            .await?
        }
        "preview" | "publish" | "validate" => {
            s.call(&format!("drafts/{}/{action}", id()?), Some(json!({})), None)
                .await?
        }
        _ => return Err(DENIED),
    };
    require(s.active())?;
    Ok(Json(result).into_response())
}

#[test]
fn agent_run_source_is_optional_and_encoded() {
    let mut input = Input {
        key: Some("agent/a".into()),
        base: Some(15),
        config: json!({"status":"Failed"}),
        ..Input::default()
    };
    let path = runs(&input).unwrap();
    assert_eq!(path, "runs?offset=15&limit=15&agent=a&status=Failed");
    input.config["source"] = json!("Web&agent=b");
    assert_eq!(
        runs(&input).unwrap(),
        format!("{path}&source=Web%26agent%3Db")
    );
}
