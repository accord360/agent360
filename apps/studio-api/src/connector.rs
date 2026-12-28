//! Host-only RPC over a private Unix socket. The selected role is fixed at launch.
use super::*;
use std::{
    fs,
    os::unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt},
    process::Stdio,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
mod writer;
pub(super) async fn exchange(socket: &PathBuf, req: Value) -> Result<Value> {
    let res = client(Some(socket))?
        .post("http://localhost/request")
        .timeout(Duration::from_secs(30))
        .json(&req)
        .send()
        .await
        .map_err(|_| OFFLINE)?;
    serde_json::from_slice(&gateway::bounded(res, 4 << 20).await?).map_err(|_| OFFLINE)
}
pub(super) async fn rpc(envs: &HashMap<String, String>, request: Value) -> Result<Value> {
    let data = serde_json::to_vec(&request).map_err(|_| INVALID)?;
    require(data.len() <= 524288)?;
    let key = if envs.contains_key("AGENT360_GITHUB_USER_ID") {
        "AGENT360_GITHUB_HOST"
    } else {
        "AGENT360_SOURCE_HOST"
    };
    let host = match var(key) {
        Some(value) => PathBuf::from(value),
        None => env::current_exe().map_err(|_| OFFLINE)?,
    };
    require(host.is_absolute())?;
    let mut child = tokio::process::Command::new(host)
        .args(["sources", "rpc"])
        .env_clear()
        .env("PATH", var("PATH").unwrap_or_default())
        .envs(envs)
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| OFFLINE)?;
    tokio::time::timeout(Duration::from_secs(27), async {
        child
            .stdin
            .take()
            .ok_or(OFFLINE)?
            .write_all(&data)
            .await
            .map_err(|_| OFFLINE)?;
        let mut bytes = Vec::new();
        child
            .stdout
            .take()
            .ok_or(OFFLINE)?
            .take(1048578)
            .read_to_end(&mut bytes)
            .await
            .map_err(|_| OFFLINE)?;
        require(bytes.len() <= 1048577 && child.wait().await.map_err(|_| OFFLINE)?.success())?;
        serde_json::from_slice(&bytes).map_err(|_| OFFLINE)
    })
    .await
    .map_err(|_| OFFLINE)?
}
fn reader() -> std::io::Result<HashMap<String, String>> {
    let output = std::process::Command::new(env::current_exe()?)
        .env_clear()
        .env("PATH", var("PATH").unwrap_or_default())
        .env("AGENT360_LOCAL_CHECKOUT", "/repo")
        .args(["sources", "identify"])
        .output()?;
    let id = String::from_utf8_lossy(&output.stdout);
    let id = id.trim();
    let bad =
        || std::io::Error::other("Unverified source checkout or incompatible connector state");
    let repository = var("SOURCE_REPOSITORY").ok_or_else(bad)?;
    if !output.status.success() || id.is_empty() || repository.split('/').count() != 2 {
        return Err(bad());
    }
    let token = "/state/token";
    if !std::path::Path::new(token).try_exists()? {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(token)
            .and_then(|mut file| {
                std::io::Write::write_all(
                    &mut file,
                    entropy::<32>()
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>()
                        .as_bytes(),
                )
            })?;
    }
    let secret = fs::read_to_string(token)?;
    let secret = secret.trim();
    if secret.len() != 64 || !secret.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(bad());
    }
    let cfg = "/state/source.json";
    let registration = json!({"tenant":"local","principal":"developer","state":"/state/selections.sqlite","installations":[{"adapter":{"provider":"local","root":"/repo"},"grant":{"tenant":"local","principal":"developer","instance":"desktop","installation":"workstation","expires_ms":now()+604800000,"repositories":[{"id":id,"locator":repository}]},"projects":[{"repository":id,"project":{"id":var("SOURCE_PROJECT").unwrap_or("default".into()),"application":var("SOURCE_APPLICATION").unwrap_or("gtm-agents-demo".into()),"root":var("SOURCE_DIRECTORY").unwrap_or("apps/examples/gtm-agents".into())}}]}]});
    if std::path::Path::new(cfg).try_exists()? {
        let mut old: Value = serde_json::from_slice(&fs::read(cfg)?).map_err(|_| bad())?;
        if let Some(expires) = old.pointer_mut("/installations/0/grant/expires_ms") {
            *expires = registration["installations"][0]["grant"]["expires_ms"].clone();
        }
        if old != registration {
            return Err(bad());
        }
    }
    fs::write("/state/source.next", registration.to_string())?;
    fs::rename("/state/source.next", cfg)?;
    Ok(HashMap::from([
        ("AGENT360_SOURCE_CONFIG".into(), cfg.into()),
        ("AGENT360_SOURCE_SECRET".into(), secret.to_owned()),
    ]))
}

enum Service {
    Read(HashMap<String, String>),
    Write(Box<Mutex<writer::Writer>>),
}
async fn request(State(state): State<Arc<Service>>, Json(mut data): Json<Value>) -> Response {
    let result = async {
        match state.as_ref() {
            Service::Read(vars) => {
                require(
                    matches!(
                        data["request"]["action"].as_str(),
                        Some(
                            "list"
                                | "repositories"
                                | "refs"
                                | "projects"
                                | "open"
                                | "status"
                                | "refresh"
                                | "disconnect"
                        )
                    ) && data["session"].as_str().is_some_and(|s| {
                        s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
                    }),
                )?;
                data["access"] = json!(vars["AGENT360_SOURCE_SECRET"]);
                rpc(vars, data).await
            }
            Service::Write(_) => tokio::task::spawn_blocking(move || {
                let Service::Write(writer) = state.as_ref() else {
                    return Err(DENIED);
                };
                writer.lock().map_err(|_| OFFLINE)?.execute(data)
            })
            .await
            .map_err(|_| OFFLINE)?,
        }
    }
    .await;
    result
        .map(|r| Json(r).into_response())
        .unwrap_or_else(failure)
}
pub async fn serve(role: &str) -> std::io::Result<()> {
    let service = match role {
        "reader" => Service::Read(reader()?),
        "writer" => Service::Write(Box::new(Mutex::new(writer::Writer::new().map_err(
            |_| std::io::Error::other("Invalid writer grant or incompatible journal"),
        )?))),
        _ => return Err(std::io::Error::other("Expected reader or writer")),
    };
    let path = PathBuf::from(var("SOURCE_SOCKET").unwrap_or_else(|| format!("/ipc/{role}.sock")));
    if let Ok(md) = path.symlink_metadata() {
        if !md.file_type().is_socket() || tokio::net::UnixStream::connect(&path).await.is_ok() {
            return Err(std::io::Error::other("Occupied connector path"));
        }
        fs::remove_file(&path)?;
    }
    let listener = tokio::net::UnixListener::bind(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    let app = Router::new()
        .route("/request", post(request))
        .layer(DefaultBodyLimit::max(4 << 20))
        .with_state(Arc::new(service));
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
}
