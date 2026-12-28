//! Authorized Studio diagnostics. No chat dispatch, installation changes or message delivery.
use super::*;
use crate::incoming::api::surface_store::{Bundle, Slots};
use crate::outgoing::slack_web::SlackWebDelivery;
use crate::slack::SlackDelivery;
use axum::Extension;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    action: String,
    base: i64,
    #[serde(default)]
    mode: String,
    #[serde(default)]
    origin: String,
    #[serde(default)]
    bot_token: String,
    #[serde(default)]
    secret: String,
    #[serde(default)]
    revision: String,
    #[serde(default)]
    team: String,
    #[serde(default)]
    user: String,
    #[serde(default)]
    check_id: String,
}

fn rejected(status: StatusCode) -> ApiError {
    ApiError(status, Error("Surface configuration unavailable".into()))
}

fn manifest(agent: &str, surface: &str, request: &Request) -> Result<SlackManifestConfig> {
    match request.mode.as_str() {
        "http" => SlackManifestConfig::http_events(surface, agent, &request.origin),
        "socket" if request.origin.is_empty() => {
            Ok(SlackManifestConfig::socket_mode(surface, agent))
        }
        "socket" => SlackManifestConfig::socket_mode_with_origin(surface, agent, &request.origin),
        _ => Err(Error("Unknown transport".into())),
    }
}

fn credential(value: &str, prefix: &str) -> bool {
    value.len() <= 4096
        && value
            .strip_prefix(prefix)
            .is_some_and(|rest| !rest.is_empty())
        && value.bytes().all(|b| b.is_ascii_graphic())
}

fn may_store(access: &StudioAccess) -> bool {
    access.components.is_none() && access.edit && access.execute && access.preview && access.publish
}

pub(super) async fn handle<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    Path((agent, surface)): Path<(String, String)>,
    slots: Option<Extension<Arc<Slots>>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Reply {
    let operator = access(&state, &headers)?;
    let binding = format!("binding/{}", json!([agent, surface]));
    if !operator.permits(&binding) {
        return Err(forbidden());
    }
    let invalid = || rejected(StatusCode::UNPROCESSABLE_ENTITY);
    let request: Request = serde_json::from_value(body).map_err(|_| invalid())?;
    if request.origin.len() > 1024 || request.origin.chars().any(char::is_whitespace) {
        return Err(invalid());
    }
    let slot = slots
        .and_then(|Extension(all)| all.get(&agent).cloned())
        .filter(|slot| slot.surface == surface);
    let action = request.action.as_str();
    if !matches!(
        action,
        "details" | "test" | "manifest" | "verify" | "save" | "begin-dm" | "watch-dm"
    ) {
        return Err(invalid());
    }
    if (matches!(action, "test" | "begin-dm" | "watch-dm") && !operator.execute)
        || (matches!(action, "verify" | "save") && (!may_store(&operator) || slot.is_none()))
    {
        return Err(forbidden());
    }
    crate::observability::spawn_blocking(move || -> Reply {
        let conflict = || rejected(StatusCode::CONFLICT);
        let failed = || rejected(StatusCode::SERVICE_UNAVAILABLE);
        let auth_failed = || rejected(StatusCode::BAD_GATEWAY);
        let check = || {
            let snapshot = state.app.snapshot(None).map_err(|_| failed())?;
            if snapshot.generation != request.base {
                return Err(conflict());
            }
            let registered = snapshot.components.get(&binding).ok_or_else(forbidden)?;
            let owner = snapshot
                .components
                .get(&format!("agent/{agent}"))
                .ok_or_else(forbidden)?;
            Ok(registered.config["enabled"] == true
                && owner.config["internal"] != true
                && state.app.has_chat_triggered_workflow(
                    &agent,
                    &surface,
                    &state.settings.user_message_trigger,
                ))
        };
        let enabled = check()?;
        let action = request.action.as_str();
        if matches!(action, "test" | "begin-dm") {
            state.app.release_ready().map_err(|_| failed())?;
        }
        let definition = state
            .app
            .agent_definition(&agent)
            .map_err(|_| forbidden())?;
        match state.app.surface(&surface).map_err(|_| forbidden())? {
            ChatSurface::Web => {
                if !matches!(action, "details" | "test") {
                    return Err(invalid());
                }
                Ok(Json(json!({
                    "kind":"web", "enabled":enabled,
                    "ready":enabled && surface == state.settings.web_surface,
                    "can_test":operator.execute
                })))
            }
            ChatSurface::Slack => {
                let connection = state
                    .slack_connections
                    .entries
                    .get(&agent)
                    .filter(|entry| entry.surface == surface);
                let live = connection.and_then(|c| c.probe.as_ref());
                let config = connection.and_then(|c| c.manifest.as_ref());
                let transport = live.map(|_| {
                    if config.is_some_and(SlackManifestConfig::is_socket) {
                        "socket"
                    } else {
                        "http"
                    }
                });
                if matches!(action, "begin-dm" | "watch-dm") {
                    let bot = live.filter(|_| enabled).ok_or_else(conflict)?;
                    let owner = operator.caller.id();
                    if action == "begin-dm" {
                        let (prompt, id) = bot.begin_check(owner, &agent).map_err(|_| failed())?;
                        // Use the active transport, even when a replacement has been staged.
                        let callback = config
                            .and_then(|plan| plan.render(definition).ok())
                            .and_then(|manifest| {
                                manifest["settings"]["event_subscriptions"]["request_url"]
                                    .as_str()
                                    .map(str::to_owned)
                            });
                        return Ok(Json(json!({
                            "kind":"slack", "prompt":prompt, "check_id":id,
                            "transport":transport, "callback":callback,
                            "team":bot.workspace(), "user":bot.bot_user(), "stage":"waiting"
                        })));
                    }
                    return Ok(Json(json!({
                        "kind":"slack", "stage":bot.check_status(owner, &agent, &request.check_id)
                    })));
                }
                let slot = slot.as_ref().filter(|_| may_store(&operator));
                let saved = slot
                    .map(|s| s.read())
                    .transpose()
                    .map_err(|_| failed())?
                    .flatten();
                let active = slot.and_then(|s| s.active.as_deref());
                let mut view = json!({
                    "kind":"slack", "enabled":enabled, "ready":enabled && live.is_some(),
                    "can_test":operator.execute, "can_save":slot.is_some(),
                    "transport":transport, "host_mode":slot.and_then(|s| s.host_mode),
                    "origin":config.and_then(SlackManifestConfig::origin),
                    "saved_mode":saved.as_ref().map(|s| &s.mode),
                    "saved_origin":saved.as_ref().map(|s| &s.origin),
                    "revision":saved.as_ref().map(|s| s.revision.as_str()).unwrap_or_default(),
                    "pending":saved.as_ref().is_some_and(|s| Some(s.revision.as_str()) != active),
                });
                match action {
                    "details" => {}
                    "manifest" => {
                        let plan = manifest(&agent, &surface, &request).map_err(|_| invalid())?;
                        view["manifest"] = plan.render(definition).map_err(|_| invalid())?;
                    }
                    "test" => {
                        let bot = live.filter(|_| enabled).ok_or_else(conflict)?;
                        bot.validate_connection().map_err(|_| auth_failed())?;
                        view["team"] = json!(bot.workspace());
                        view["user"] = json!(bot.bot_user());
                    }
                    "verify" | "save" => {
                        let slot = slot.ok_or_else(forbidden)?;
                        manifest(&agent, &surface, &request)
                            .and_then(|plan| plan.render(definition))
                            .map_err(|_| invalid())?;
                        let socket = request.mode == "socket";
                        let valid_secret = if socket {
                            credential(&request.secret, "xapp-")
                        } else {
                            request.secret.len() == 32
                                && request.secret.bytes().all(|c| c.is_ascii_hexdigit())
                        };
                        if !credential(&request.bot_token, "xoxb-") || !valid_secret {
                            return Err(invalid());
                        }
                        let (team, user) = SlackWebDelivery::inspect_bot(&request.bot_token)
                            .map_err(|_| auth_failed())?;
                        if live.is_some_and(|bot| {
                            bot.workspace() != team || bot.bot_user() != Some(user.as_str())
                        }) || saved
                            .as_ref()
                            .is_some_and(|s| s.team != team || s.user != user)
                        {
                            return Err(rejected(StatusCode::PRECONDITION_FAILED));
                        }
                        view["team"] = json!(team);
                        view["user"] = json!(user);
                        if action == "save" {
                            if request.team != team || request.user != user || check()? != enabled {
                                return Err(conflict());
                            }
                            let revision = slot
                                .save(
                                    &request.revision,
                                    Bundle {
                                        revision: String::new(),
                                        team,
                                        user,
                                        mode: request.mode,
                                        origin: request.origin.clone(),
                                        bot_token: request.bot_token,
                                        secret: request.secret,
                                    },
                                )
                                .map_err(|err| {
                                    if err.0 == "Surface settings changed" {
                                        conflict()
                                    } else {
                                        failed()
                                    }
                                })?;
                            view["revision"] = json!(revision);
                            view["saved_mode"] = json!(if socket { "socket" } else { "http" });
                            view["saved_origin"] = json!(request.origin);
                            view["pending"] = json!(true);
                        }
                    }
                    _ => return Err(invalid()),
                }
                Ok(Json(view))
            }
        }
    })
    .await
    .map_err(|_| rejected(StatusCode::INTERNAL_SERVER_ERROR))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staging_requires_full_operator_permissions() {
        let mut operator = StudioAccess {
            caller: VerifiedCaller::new("editor").unwrap(),
            traces: false,
            edit: true,
            execute: true,
            publish: true,
            preview: true,
            components: None,
        };
        assert!(may_store(&operator));
        operator.components = Some(Default::default());
        assert!(!may_store(&operator));
        operator.components = None;
        operator.publish = false;
        assert!(!may_store(&operator));
        operator.publish = true;
        operator.execute = false;
        assert!(!may_store(&operator));
    }

    #[test]
    fn manifest_preview_and_tokens_are_transport_specific() {
        let mut request: Request = serde_json::from_value(json!({
            "action":"manifest", "mode":"http", "base":1, "origin":"http://localhost"
        }))
        .unwrap();
        assert!(manifest("gtm", "slack", &request).is_err());
        request.origin = "https://hooks.example.org".into();
        assert!(!manifest("gtm", "slack", &request).unwrap().is_socket());
        request.origin.clear();
        request.mode = "socket".into();
        assert!(manifest("gtm", "slack", &request).unwrap().is_socket());
        assert!(!credential("xapp-example", "xoxb-"));
        assert!(!credential("xoxb-test\n", "xoxb-"));
        assert!(credential("xoxb-example", "xoxb-"));
    }
}
