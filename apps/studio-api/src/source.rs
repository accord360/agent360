//! One-use approvals and provider sessions. No source grant is inferred from a runtime token.
use super::*;
use sha2::{Digest, Sha256};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
const SOURCE: &str = "agent360-source";
const ATTEMPT: &str = "agent360-attempt";
const CALLBACK: &str = "/auth/github/callback";
struct Attempt {
    state: String,
    verifier: String,
    deadline: u64,
    github: bool,
    previous: String,
    project: String,
}
#[derive(Clone)]
struct Grant {
    project: String,
    expires: u64,
    provider: Option<Provider>,
    instances: Vec<String>,
    reader: Option<PathBuf>,
}
#[derive(Clone)]
struct Provider {
    user: String,
    token: String,
    secret: String,
}
#[derive(Default)]
pub(super) struct Store {
    attempts: Mutex<HashMap<String, Attempt>>,
    grants: Mutex<HashMap<String, Grant>>,
}
impl Store {
    pub(super) fn clear(&self, h: &HeaderMap) {
        let sid = cookie(h, "agent360-session").unwrap_or_default();
        let pending = cookie(h, ATTEMPT).unwrap_or_default();
        self.attempts.lock().unwrap().retain(|k, a| {
            k != pending && (sid.is_empty() || a.project != sid) && a.deadline > now()
        });
        self.grants
            .lock()
            .unwrap()
            .remove(cookie(h, SOURCE).unwrap_or_default());
    }
}
fn directory() -> Option<PathBuf> {
    let p = PathBuf::from(var("AGENT360_SOURCE_APPROVAL_DIR")?);
    let md = p.symlink_metadata().ok()?;
    (p.is_absolute()
        && md.is_dir()
        && md.permissions().mode() & 0o077 == 0
        && p.canonicalize().ok()? == p)
        .then_some(p)
}
pub fn approve(code: &str) -> std::io::Result<()> {
    let dir = directory()
        .filter(|_| {
            code.len() == 43
                && code
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        })
        .ok_or_else(|| {
            std::io::Error::other("Expected a private Studio approval directory and request code")
        })?;
    std::fs::OpenOptions::new()
        .create_new(true)
        .mode(0o600)
        .write(true)
        .open(dir.join(code))?
        .sync_all()
}
fn github() -> bool {
    ["CLIENT_ID", "CLIENT_SECRET", "TENANT", "CONFIG_DIR"]
        .iter()
        .all(|k| var(&format!("AGENT360_GITHUB_{k}")).is_some())
}
fn target(app: &App, h: &HeaderMap) -> Option<PathBuf> {
    if let Ok(s) = app.session(h)
        && s.host.granted()
    {
        s.host.cfg.reader.clone()
    } else if app.targets.len() == 1 {
        app.targets.values().next()?.cfg.reader.clone()
    } else {
        None
    }
}
fn id() -> String {
    let b = entropy::<16>();
    let h = format!("{:032x}", u128::from_ne_bytes(b));
    format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    )
}
async fn exchange(g: &Grant, sid: &str, request: &Value) -> Result<Value> {
    require(g.expires > now())?;
    let mut packet = json!({"session":sid,"request":request});
    let raw = if let Some(path) = &g.reader {
        connector::exchange(path, packet).await?
    } else {
        let mut envs = HashMap::new();
        if let Some(p) = &g.provider {
            require(request["action"] != "review")?;
            let dir = PathBuf::from(var("AGENT360_GITHUB_CONFIG_DIR").ok_or(DENIED)?);
            require(dir.is_absolute())?;
            packet["access"] = json!(p.secret);
            envs.insert(
                "AGENT360_SOURCE_CONFIG".into(),
                dir.join(format!("{}.json", p.user))
                    .to_str()
                    .ok_or(DENIED)?
                    .to_owned(),
            );
            envs.insert("AGENT360_SOURCE_SECRET".into(), p.secret.clone());
            envs.insert("AGENT360_GITHUB_USER_TOKEN".into(), p.token.clone());
            envs.insert("AGENT360_GITHUB_USER_ID".into(), p.user.clone());
            envs.insert(
                "AGENT360_GITHUB_TENANT".into(),
                var("AGENT360_GITHUB_TENANT").ok_or(DENIED)?,
            );
        } else {
            envs.extend(env::vars().filter(|(k, _)| {
                matches!(
                    k.as_str(),
                    "AGENT360_SOURCE_CONFIG" | "AGENT360_SOURCE_SECRET"
                ) || k.starts_with("AGENT360_SOURCE_PROVIDER_")
            }));
            packet["access"] = json!(envs.get("AGENT360_SOURCE_SECRET").ok_or(DENIED)?);
        }
        connector::rpc(&envs, packet).await?
    };
    if let Some(e) = raw["error"].as_str() {
        return Ok(
            json!({"error":match e{"invalid"|"missing"|"stale"|"denied"|"cancelled"|"throttled"|"limit"|"unsupported"|"not_git"|"missing_commit"=>e,_=>"unavailable"}}),
        );
    }
    let mut result = json!({"expires":g.expires});
    for key in ["view", "projects", "refs", "repositories", "installations"] {
        if let Some(v) = raw.get(key) {
            result[key] = v.clone();
        }
    }
    if let Some(rows) = result
        .get_mut("installations")
        .and_then(Value::as_array_mut)
    {
        rows.retain(|r| (r["provider"]["key"] == "github") == g.provider.is_some());
    }
    if g.provider.is_none() && g.reader.is_none() {
        if request["action"] == "review" {
            result["review"] = raw["review"].clone()
        }
        if raw["review_enabled"] == true {
            result["reviewTicket"] = raw["ticket"].clone()
        }
    }
    Ok(result)
}
fn active(app: &App, project: &str) -> bool {
    project.is_empty()
        || app
            .sessions
            .lock()
            .unwrap()
            .get(project)
            .is_some_and(|s| s.active() && s.host.granted())
}
async fn establish(
    app: &App,
    a: Attempt,
    reader: Option<PathBuf>,
    provider: Option<Provider>,
    lifetime: u64,
) -> Result<Response> {
    let sid = id();
    let mut grant = Grant {
        project: a.project,
        expires: now() + lifetime * 1000,
        provider,
        instances: vec![],
        reader,
    };
    let data = exchange(&grant, &sid, &json!({"action":"list"})).await?;
    let rows = data["installations"].as_array().ok_or(DENIED)?;
    grant.instances = rows
        .iter()
        .filter_map(|v| v["instance"].as_str().map(str::to_owned))
        .collect();
    require(!grant.instances.is_empty() && active(app, &grant.project) && a.deadline > now())?;
    let mut grants = app.sources.grants.lock().unwrap();
    grants.retain(|key, g| key != &a.previous && g.expires > now());
    require(grants.len() < 256)?;
    grants.insert(sid.clone(), grant);
    let mut r = if a.github {
        axum::response::Redirect::to("/connect-project").into_response()
    } else {
        Json(data).into_response()
    };
    app.set_cookie(&mut r, SOURCE, &sid, lifetime);
    app.set_cookie(&mut r, ATTEMPT, "", 0);
    Ok(r)
}
pub(super) async fn handle(app: &App, h: &HeaderMap, cmd: Value) -> Result<Response> {
    let action = cmd["action"].as_str().ok_or(INVALID)?;
    let project = cookie(h, "agent360-session").unwrap_or_default();
    let pending = cookie(h, ATTEMPT).unwrap_or_default();
    let sid = cookie(h, SOURCE).unwrap_or_default();
    let reader = target(app, h);
    let local = directory().is_some()
        && (reader.is_some()
            || (var("AGENT360_SOURCE_CONFIG").is_some() || var("AGENT360_SOURCE_HOST").is_some())
                && var("AGENT360_SOURCE_SECRET").is_some_and(|s| s.len() >= 32));
    let methods = json!({"local":local,"github":github(),"compose":reader.is_some(), "generated":var("AGENT360_STUDIO_TARGETS").is_some()});
    if matches!(action, "local" | "github" | "cancel") {
        let mut attempts = app.sources.attempts.lock().unwrap();
        attempts.retain(|k, a| k != pending && a.deadline > now());
        if action == "cancel" {
            return Ok(Json(json!({})).into_response());
        }
        let gh = action == "github";
        require(methods[action] == true && attempts.len() < 256 && active(app, project))?;
        let state = random();
        let verifier = random();
        let deadline = now() + 300000;
        let key = random();
        let data = if gh {
            let mut url = Url::parse("https://github.com/login/oauth/authorize").unwrap();
            url.query_pairs_mut()
                .append_pair(
                    "client_id",
                    &var("AGENT360_GITHUB_CLIENT_ID").ok_or(DENIED)?,
                )
                .append_pair("redirect_uri", &format!("{}{CALLBACK}", app.origin))
                .append_pair("state", &state)
                .append_pair(
                    "code_challenge",
                    &URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier)),
                )
                .append_pair("code_challenge_method", "S256");
            json!({"authorize":url.as_str()})
        } else {
            json!({"approval":state,"deadline":deadline})
        };
        attempts.insert(
            key.clone(),
            Attempt {
                state,
                verifier,
                deadline,
                github: gh,
                previous: sid.into(),
                project: project.into(),
            },
        );
        let mut r = Json(data).into_response();
        app.set_cookie(&mut r, ATTEMPT, &key, 300);
        return Ok(r);
    }
    if action == "approve" {
        let attempt = {
            let mut attempts = app.sources.attempts.lock().unwrap();
            let Some(a) = attempts.get(pending).filter(|a| {
                !a.github && a.deadline > now() && a.project == project && a.previous == sid
            }) else {
                return Ok(Json(json!({"error":"approval_expired"})).into_response());
            };
            if std::fs::remove_file(directory().ok_or(DENIED)?.join(&a.state)).is_err() {
                return Ok(Json(json!({"error":"waiting"})).into_response());
            }
            attempts.remove(pending).unwrap()
        };
        return establish(app, attempt, reader, None, 900).await;
    }
    let grant = app
        .sources
        .grants
        .lock()
        .unwrap()
        .get(sid)
        .filter(|g| g.expires > now() && g.project == project)
        .cloned();
    if action == "options" && grant.is_none() {
        return Ok(Json(json!({"methods":methods})).into_response());
    }
    let Some(g) = grant else {
        return Ok(Json(json!({"error":"expired"})).into_response());
    };
    require(active(app, project))?;
    if action == "disconnect" {
        app.sources.clear(h);
        let _ = exchange(&g, sid, &cmd).await;
        let mut r = Json(json!({})).into_response();
        app.set_cookie(&mut r, SOURCE, "", 0);
        return Ok(r);
    }
    require(matches!(
        action,
        "options"
            | "list"
            | "repositories"
            | "refs"
            | "projects"
            | "open"
            | "status"
            | "refresh"
            | "review"
    ))?;
    for v in [&cmd["instance"], &cmd["target"]["instance"]] {
        if let Some(k) = v.as_str() {
            require(g.instances.iter().any(|x| x == k))?
        }
    }
    let mut result = if action == "options" {
        let mut d = exchange(&g, sid, &json!({"action":"list"})).await?;
        d["methods"] = methods;
        d
    } else {
        exchange(&g, sid, &cmd).await?
    };
    require(app.sources.grants.lock().unwrap().contains_key(sid) && g.expires > now())?;
    if let Some(rows) = result
        .get_mut("installations")
        .and_then(Value::as_array_mut)
    {
        rows.retain(|r| g.instances.iter().any(|k| r["instance"] == *k));
    }
    Ok(Json(result).into_response())
}
#[derive(Deserialize)]
pub(super) struct Callback {
    state: String,
    code: String,
}
pub(super) async fn callback(
    State(app): State<App>,
    h: HeaderMap,
    q: std::result::Result<
        axum::extract::Query<Callback>,
        axum::extract::rejection::QueryRejection,
    >,
) -> Response {
    let result = async {
        app.check(&h, false)?;
        let key = cookie(&h, ATTEMPT).ok_or(DENIED)?;
        // Consume the state before any external I/O, including failed exchanges.
        let attempt = app
            .sources
            .attempts
            .lock()
            .unwrap()
            .remove(key)
            .ok_or(DENIED)?;
        let axum::extract::Query(query) = q.map_err(|_| INVALID)?;
        require(
            github()
                && attempt.github
                && query.state == attempt.state
                && !query.code.is_empty()
                && query.code.len() <= 1024
                && attempt.deadline > now()
                && active(&app, &attempt.project),
        )?;
        let client = client(None)?;
        let request = json!({
            "client_id": var("AGENT360_GITHUB_CLIENT_ID"),
            "client_secret": var("AGENT360_GITHUB_CLIENT_SECRET"),
            "code": query.code,
            "redirect_uri": format!("{}{CALLBACK}", app.origin),
            "code_verifier": attempt.verifier,
        });
        let exchange = client
            .post("https://github.com/login/oauth/access_token")
            .header("accept", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|_| OFFLINE)?;
        let data: Value = serde_json::from_slice(&gateway::bounded(exchange, 16_384).await?)
            .map_err(|_| OFFLINE)?;
        let token = data["access_token"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 4096)
            .ok_or(DENIED)?;
        let response = client
            .get("https://api.github.com/user")
            .header("user-agent", "Agent360-Studio")
            .bearer_auth(token)
            .send()
            .await
            .map_err(|_| OFFLINE)?;
        let user: Value = serde_json::from_slice(&gateway::bounded(response, 65_536).await?)
            .map_err(|_| OFFLINE)?;
        let user = user["id"]
            .as_u64()
            .filter(|u| *u > 0)
            .ok_or(DENIED)?
            .to_string();
        let lifetime = data["expires_in"].as_u64().unwrap_or(900).min(900);
        require(lifetime > 0)?;
        let provider = Provider {
            user,
            token: token.into(),
            secret: random(),
        };
        establish(&app, attempt, None, Some(provider), lifetime).await
    }
    .await;
    let mut r = result.unwrap_or_else(failure);
    r.headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    r.headers_mut()
        .insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn attempts_bound_to_project_are_cancelled_on_logout() {
        let store = Store::default();
        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, "agent360-session=first".parse().unwrap());
        for id in ["first", "other"] {
            store.attempts.lock().unwrap().insert(
                id.into(),
                Attempt {
                    state: random(),
                    verifier: random(),
                    github: true,
                    deadline: now() + 60000,
                    previous: String::new(),
                    project: id.into(),
                },
            );
        }
        store.clear(&h);
        let attempts = store.attempts.lock().unwrap();
        assert!(!attempts.contains_key("first") && attempts.contains_key("other"));
    }
}
