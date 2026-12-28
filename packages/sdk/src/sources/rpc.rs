//! One bounded request per trusted connector invocation. Only JSON over private pipes.
use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    tenant: String,
    principal: String,
    state: PathBuf,
    runtime: Option<Runtime>,
    installations: Vec<Settings>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    grant: Grant,
    projects: Vec<Allow>,
    adapter: Adapter,
    review: Option<ReviewConfig>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewConfig {
    policy: ReviewPolicy,
    token_env: Option<String>,
    expires_ms: Option<u64>,
}
#[derive(Deserialize)]
#[serde(tag = "provider", rename_all = "lowercase")]
enum Adapter {
    Local { root: PathBuf },
    Hosted { cloud: Cloud, token_env: String },
}
fn var(key: &str) -> Reply<String> {
    env::var(key).map_err(|_| Failure::Denied)
}
fn admin() -> Reply<SourceHost> {
    let path = PathBuf::from(var("AGENT360_SOURCE_CONFIG")?);
    check(path.is_absolute())?;
    let file = std::fs::File::open(path).map_err(|_| Failure::Unavailable)?;
    let cfg: Config =
        serde_json::from_reader(file.take(1_048_576)).map_err(|_| Failure::Invalid)?;
    // Studio supplies the user identity only after the server-side GitHub
    // code exchange. Never fall back to installation-wide credentials here.
    let github = if env::var_os("AGENT360_GITHUB_USER_ID").is_some() {
        let id = var("AGENT360_GITHUB_USER_ID")?;
        check(
            id.parse::<u64>().is_ok()
                && cfg.principal == format!("github-{id}")
                && cfg.tenant == var("AGENT360_GITHUB_TENANT")?,
        )?;
        Some(var("AGENT360_GITHUB_USER_TOKEN")?)
    } else {
        None
    };
    let mut host = SourceHost::new(cfg.tenant, cfg.principal, &cfg.state, cfg.runtime)?;
    for item in cfg.installations {
        let mut g = item.grant;
        if let Some(token) = &github {
            check(
                matches!(
                    item.adapter,
                    Adapter::Hosted {
                        cloud: Cloud::GitHub,
                        ..
                    }
                ) && item.review.is_none(),
            )?;
            if g.expires_ms <= unix_time_ms() {
                continue;
            }
            let mut provider = Hosted::new(Cloud::GitHub, g.installation.clone(), token.clone())?;
            match provider.restrict_github_user(&mut g, &ExecutionControl::default()) {
                Err(Failure::Missing) => continue,
                other => other?,
            }
            if !g.repositories.is_empty() {
                host.register(g, item.projects, provider)?;
            }
            continue;
        }
        match item.adapter {
            Adapter::Local { root } => {
                let instance = g.instance.clone();
                host.register(g, item.projects, Local::open(&root)?)?;
                if let Some(review) = item.review {
                    check(
                        review.policy.hosting == Hosting::Local
                            && review.policy.scope.instance == instance
                            && review.token_env.is_none()
                            && review.expires_ms.is_none(),
                    )?;
                    host.enable_reviews(review.policy)?;
                }
            }
            Adapter::Hosted { cloud, token_env } => {
                check(token_env.starts_with("AGENT360_SOURCE_PROVIDER_"))?;
                let p = Hosted::new(cloud, g.installation.clone(), var(&token_env)?)?;
                if let Some(review) = item.review {
                    let write_env = review.token_env.ok_or(Failure::Denied)?;
                    check(
                        write_env.starts_with("AGENT360_SOURCE_PROVIDER_")
                            && token_env != write_env
                            && review.policy.scope.instance == g.instance,
                    )?;
                    let token = var(&write_env)?;
                    check(token != var(&token_env)?)?;
                    let client = CloudReviews::new(
                        cloud,
                        review.policy.scope.clone(),
                        token,
                        review.expires_ms.ok_or(Failure::Denied)?,
                    )?;
                    host.register(g, item.projects, WithReviews(p, client))?;
                    host.enable_reviews(review.policy)?;
                } else {
                    host.register(g, item.projects, p)?
                }
            }
        }
    }
    Ok(host)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Packet {
    access: String,
    session: String,
    request: Request,
}
fn dispatch(p: Packet, build: impl FnOnce() -> Reply<SourceHost>) -> Reply<Value> {
    let secret = var("AGENT360_SOURCE_SECRET")?;
    if !(32..=1024).contains(&secret.len())
        || p.access.len() > 1024
        || planner::hash(&secret)? != planner::hash(&p.access)?
    {
        return Err(Failure::Denied);
    }
    let c = ExecutionControl::new(Some(unix_time_ms() + 24_000));
    build()?.execute(&p.session, p.request, &c)
}
/// Public entry point for an independently compiled connector executable.
pub fn serve_one(build: impl FnOnce() -> Reply<SourceHost>) {
    let packet =
        serde_json::from_reader(std::io::stdin().take(524289)).map_err(|_| Failure::Invalid);
    let result = packet
        .and_then(|p| dispatch(p, build))
        .unwrap_or_else(|e| json!({"error":e}));
    println!("{result}");
}
fn run(args: &[String]) -> Reply<Value> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let request = match args.as_slice() {
        ["list"] => Request::List,
        ["repositories", i] => Request::Repositories {
            instance: i.to_string(),
        },
        ["refs", i, l] => Request::Refs {
            instance: i.to_string(),
            locator: l.to_string(),
        },
        [cmd, i, l, b, sha, rest @ ..] => {
            let target = Target {
                instance: i.to_string(),
                locator: l.to_string(),
                branch: b.to_string(),
                commit: ObjectId(sha.to_string()),
            };
            match (*cmd, rest) {
                ("projects", []) => Request::Projects { target },
                ("open", [id]) => Request::Open {
                    target,
                    project: id.to_string(),
                },
                _ => return Err(Failure::Invalid),
            }
        }
        ["status"] => Request::Status,
        ["refresh"] => Request::Refresh,
        ["disconnect"] => Request::Disconnect,
        _ => return Err(Failure::Invalid),
    };
    let p = Packet {
        access: var("AGENT360_SOURCE_ACCESS")?,
        session: format!(
            "cli-{}",
            env::var("AGENT360_SOURCE_SESSION").unwrap_or("default".into())
        ),
        request,
    };
    let Some(path) = env::var_os("AGENT360_SOURCE_HOST") else {
        return dispatch(p, admin);
    };
    check(Path::new(&path).is_absolute())?;
    let inherited = env::vars_os().filter(|(key, _)| {
        let Some(k) = key.to_str() else { return false };
        matches!(
            k,
            "PATH" | "AGENT360_SOURCE_SECRET" | "AGENT360_SOURCE_CONFIG"
        ) || k.starts_with("AGENT360_SOURCE_PROVIDER_")
    });
    let mut child = Command::new(path)
        .env_clear()
        .envs(inherited)
        .args(["sources", "rpc"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::Unavailable)?;
    let input = serde_json::to_vec(&p).map_err(|_| Failure::Invalid)?;
    let mut pipe = child.stdin.take().ok_or(Failure::Unavailable)?;
    let out = child.stdout.take().ok_or(Failure::Unavailable)?;
    let worker = std::thread::spawn(move || {
        pipe.write_all(&input)?;
        drop(pipe);
        let mut output = vec![];
        out.take(1_048_578).read_to_end(&mut output)?;
        Ok::<_, std::io::Error>(output)
    });
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|_| Failure::Unavailable)? {
            if !status.success() {
                return Err(Failure::Unavailable);
            }
            break;
        }
        if start.elapsed().as_secs() >= 27 {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Failure::Cancelled);
        }
        std::thread::sleep(std::time::Duration::from_millis(5))
    }
    let bytes = worker
        .join()
        .map_err(|_| Failure::Unavailable)?
        .map_err(|_| Failure::Unavailable)?;
    if bytes.len() > 1_048_577 {
        return Err(Failure::Limit);
    }
    serde_json::from_slice(&bytes).map_err(|_| Failure::Invalid)
}
pub fn command(args: &[String]) -> crate::Result<()> {
    if args == ["rpc"] {
        serve_one(admin);
        return Ok(());
    }
    if args == ["identify"] {
        let p = env::var_os("AGENT360_LOCAL_CHECKOUT")
            .ok_or_else(|| crate::Error("select a trusted local checkout".into()))?;
        let repo = Local::open(Path::new(&p)).map_err(|e| crate::Error(e.to_string()))?;
        println!("{}", repo.identity());
        return Ok(());
    }
    let result = run(args).map_err(|e| crate::Error(e.to_string()))?;
    if result.get("error").is_some() {
        return Err(crate::Error("source request denied or unavailable".into()));
    }
    println!("{result}");
    Ok(())
}
