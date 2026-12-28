use super::*;
use serde_json::{Value, json};
use std::io::Write;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    pub version: u8,
    pub root: PathBuf,
    pub stack: String,
    pub settings: Settings,
    pub projects: Vec<Project>,
    pub digest: String,
}
fn variables(name: &str) -> String {
    format!("${{{name}:-}}")
}
fn health(command: Value) -> Value {
    json!({"test":command,"interval":"3s","timeout":"3s","retries":30})
}
fn volume(doc: &mut Value, k: &str) {
    doc["volumes"][k] = json!({});
}
fn mount(path: &Path, dest: &str, ro: bool) -> Value {
    json!({"type":"bind","source":path,"target":dest,"read_only":ro,"bind":{"create_host_path":false}})
}
fn needs(p: &Project, s: &str) -> bool {
    p.recipe.services.iter().any(|x| x == s)
}
fn input(p: &Project, name: &str) -> String {
    if p.gtm {
        name.to_owned()
    } else {
        format!(
            "AGENT360_{}_{}",
            p.key.replace('-', "_").to_ascii_uppercase(),
            name
        )
    }
}
impl Plan {
    pub fn required(&self) -> BTreeSet<String> {
        let mut required = BTreeSet::new();
        for p in &self.projects {
            for name in &p.recipe.config {
                required.insert(input(p, name));
            }
            if needs(p, "postgres") {
                required.insert(input(p, "AGENT360_COMPOSE_POSTGRES_PASSWORD"));
            }
        }
        if self.settings.slack == "http" {
            required.extend([
                "NGROK_AUTHTOKEN".into(),
                "AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_PUBLIC_BASE_URL".into(),
            ]);
        }
        required
    }
    fn new(
        root: PathBuf,
        dest: &Path,
        settings: Settings,
        ids: Vec<String>,
        old: Option<&Self>,
    ) -> Res<Self> {
        let (list, explicit) = inventory(&root)?;
        let mut projects = select(list, ids, explicit)?;
        if settings.slack != "off" {
            check(
                projects.iter().any(|p| p.gtm),
                "Slack requires the GTM recipe",
            )?;
        }
        let mut used = BTreeSet::from([settings.studio_port]);
        if let Some(prev) = old.filter(|o| o.settings.api_port == settings.api_port) {
            for p in &mut projects {
                if let Some(saved) = prev.projects.iter().find(|s| s.id == p.id) {
                    check(
                        saved.application == p.application
                            && saved.directory == p.directory
                            && saved.workspace == p.workspace,
                        "Project mapping changed. Use a new setup directory",
                    )?;
                    check(
                        saved.port >= settings.api_port && used.insert(saved.port),
                        "Port collision",
                    )?;
                    p.port = saved.port;
                }
            }
        }
        for p in &mut projects {
            if p.port == 0 {
                p.port = (settings.api_port..=u16::MAX)
                    .find(|v| used.insert(*v))
                    .ok_or("No API port available")?
            }
        }
        let stack = format!(
            "agent360-{}",
            &hash(format!("{}\n{}", text(&root)?, text(dest)?))[..12]
        );
        let mut plan = Self {
            version: 1,
            root,
            stack,
            settings,
            projects,
            digest: String::new(),
        };
        plan.digest = hash(plan.render()?);
        Ok(plan)
    }
    pub fn render(&self) -> Res<String> {
        let cfg = &self.settings;
        let mut d = json!({"name":self.stack,"services":{},"volumes":{},"networks":{"studio":{}}});
        let build_studio = self.root.join("apps/studio-web/Dockerfile").is_file()
            && self.root.join("apps/studio-api/Cargo.toml").is_file();
        let mut studio = json!({"networks":["studio"],"environment":{"STUDIO_ORIGIN":format!("http://127.0.0.1:{}",cfg.studio_port),"HOST":"0.0.0.0","PORT":"3612"},"ports":[format!("127.0.0.1:{}:3612",cfg.studio_port)],"depends_on":{},"volumes":[],"healthcheck":health(json!(["CMD","curl","-fsS","http://127.0.0.1:3612/ready"]))});
        if build_studio {
            d["secrets"] = json!({"studio-npmrc":{"file":"${STUDIO_NPMRC:-${HOME}/.npmrc}"}});
            studio["build"] = json!({"context":self.root,"dockerfile":"apps/studio-web/Dockerfile","secrets":["studio-npmrc"]});
        } else {
            studio["image"] = json!("agent360-studio:local");
        }
        let mut targets = json!({});
        if self.projects.iter().any(|p| needs(p, "victoria")) {
            d["networks"]["telemetry"] = json!({"internal":true});
            volume(&mut d, "telemetry-key");
            d["services"]["telemetry-init"] = json!({"image":"postgres:17-bookworm","network_mode":"none","volumes":["telemetry-key:/telemetry-key"],"entrypoint":["sh","-ec"],"command":["umask 077; if ! test -s /telemetry-key/password; then od -An -N32 -tx1 /dev/urandom | tr -d '[:space:]' > /telemetry-key/tmp; test \"$$(wc -c < /telemetry-key/tmp)\" = 64; chown 65532:65532 /telemetry-key/tmp; mv /telemetry-key/tmp /telemetry-key/password; fi"]});
            for (name, image) in [
                ("victoria-logs", "victoriametrics/victoria-logs:v1.53.0"),
                ("victoria-traces", "victoriametrics/victoria-traces:v0.12.1"),
                (
                    "victoria-metrics",
                    "victoriametrics/victoria-metrics:v1.148.0",
                ),
            ] {
                volume(&mut d, name);
                d["services"][name] = json!({"image":image,"networks":["telemetry"],"depends_on":{"telemetry-init":{"condition":"service_completed_successfully"}},"volumes":[format!("{name}:/data"),"telemetry-key:/telemetry-key:ro"],"command":["-storageDataPath=/data","-retentionPeriod=7d","-httpAuth.username=agent360","-httpAuth.password=file:///telemetry-key/password","-memory.allowedBytes=96MiB"]});
            }
        }
        for p in &self.projects {
            let k = &p.key;
            let name = format!("{k}-harness");
            let recipe = &p.recipe;
            let port = recipe.port;
            let dir = self.root.join(&p.directory);
            let mut env = json!({"AGENT360_GTM_PRIVATE_STUDIO":"1","AGENT360_STUDIO_SURFACE_DIR":"/studio-state","AGENT360_STUDIO_SURFACE_KEY_DIR":"/studio-keys","AGENT360_STUDIO_ADMIN_SOCKET":recipe.admin});
            for var in &recipe.config {
                env[var] = json!(variables(&input(p, var)));
            }
            let mut volumes = vec![];
            let mut networks = vec![k.clone()];
            let mut deps = json!({});
            d["networks"][k] = json!({});
            for (n, target) in [
                ("ipc", "/studio-ipc"),
                ("state", "/studio-state"),
                ("keys", "/studio-keys"),
            ] {
                let vol = format!("{k}-{n}");
                volume(&mut d, &vol);
                volumes.push(format!("{vol}:{target}"));
            }
            if needs(p, "victoria") {
                networks.push("telemetry".into());
                volumes.push("telemetry-key:/telemetry-key:ro".into());
                env["AGENT360_VICTORIA"] = json!("1");
                env["AGENT360_TRACE_CAPACITY"] = json!("20000");
                env["OTEL_SERVICE_NAME"] = json!(format!("agent360-{k}"));
                env["OTEL_METRIC_EXPORT_INTERVAL"] = json!("10000");
                for (s, port, prefix) in [
                    ("logs", 9428, "insert/"),
                    ("traces", 10428, "insert/"),
                    ("metrics", 8428, ""),
                ] {
                    deps[format!("victoria-{s}")] = json!({"condition":"service_started"});
                    env[format!("OTEL_EXPORTER_OTLP_{}_ENDPOINT", s.to_uppercase())] = json!(
                        format!("http://victoria-{s}:{port}/{prefix}opentelemetry/v1/{s}")
                    );
                }
            }
            if needs(p, "postgres") {
                let db = format!("{k}-postgres");
                let password = variables(&input(p, "AGENT360_COMPOSE_POSTGRES_PASSWORD"));
                volume(&mut d, &db);
                d["services"][&db] = json!({"image":"postgres:17-bookworm","networks":[k],"environment":{"POSTGRES_DB":"agent360","POSTGRES_USER":"agent360","POSTGRES_PASSWORD":password},"volumes":[format!("{db}:/var/lib/postgresql/data")],"healthcheck":health(json!(["CMD","pg_isready","-h","127.0.0.1","-U","agent360","-d","agent360"]))});
                deps[&db] = json!({"condition":"service_healthy"});
                env["AGENT360_EXAMPLE_POSTGRES_HOST"] = json!(db);
                env["AGENT360_EXAMPLE_POSTGRES_PASSWORD"] = json!(password);
            }
            let mut probes = vec![
                "CMD".to_owned(),
                "curl".to_owned(),
                "-fsS".to_owned(),
                "--fail-early".to_owned(),
                format!("http://127.0.0.1:{port}{}", recipe.health),
            ];
            if needs(p, "victoria") {
                probes.extend(
                    [
                        "http://victoria-logs:9428/health",
                        "http://victoria-traces:10428/health",
                        "http://victoria-metrics:8428/health",
                    ]
                    .map(str::to_owned),
                );
            }
            let mut harness = json!({"networks":networks,"volumes":volumes,"ports":[format!("127.0.0.1:{}:{port}",p.port)],"healthcheck":health(json!(probes))});
            if deps != json!({}) {
                harness["depends_on"] = deps
            }
            if let Some(f) = &recipe.dockerfile {
                harness["build"] = json!({"context":if p.gtm{&self.root}else{&dir},"dockerfile":f})
            } else {
                harness["image"] = json!(recipe.image)
            }
            if p.gtm {
                env["AGENT360_EXAMPLE_MODEL_PROVIDER"] = json!("gemini");
                env["AGENT360_EXAMPLE_TOKEN"] = json!("${AGENT360_EXAMPLE_TOKEN:-}");
                env["AGENT360_EXAMPLE_STUDIO_TOKEN"] = json!("${AGENT360_EXAMPLE_STUDIO_TOKEN:-}");
                harness["command"] =
                    json!(["start-api", "0.0.0.0:3600", "--slack-mode", cfg.slack]);
                if cfg.slack != "off" {
                    for suffix in [
                        "BOT_TOKEN",
                        "SIGNING_SECRET",
                        "APP_TOKEN",
                        "PUBLIC_BASE_URL",
                    ] {
                        let var = format!("AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_{suffix}");
                        env[&var] = json!(variables(&var));
                    }
                    if cfg.slack == "http" {
                        let policy = dir.join("ngrok-slack-policy.yml");
                        check(
                            file(&policy)?
                                == include_str!(
                                    "../../../examples/gtm-agents/ngrok-slack-policy.yml"
                                ),
                            "Invalid Slack ingress policy",
                        )?;
                        d["services"]["ngrok"] = json!({"image":"ngrok/ngrok:3","depends_on":{(&name):{"condition":"service_healthy"}},"networks":[k],"command":["http",format!("http://{name}:3600"),"--url=${AGENT360_SLACK_GTM_AGENTS_DEMO__GTM_PUBLIC_BASE_URL}","--inspect=false","--traffic-policy-file=/etc/ngrok/slack.yml"],"volumes":[mount(&policy,"/etc/ngrok/slack.yml",true)],"environment":{"NGROK_AUTHTOKEN":"${NGROK_AUTHTOKEN}"}});
                    }
                }
            }
            studio["depends_on"][&name] = json!({"condition":"service_healthy"});
            studio["volumes"]
                .as_array_mut()
                .unwrap()
                .push(json!(format!("{k}-ipc:/admin/{k}:ro")));
            let mut target = json!({"socket":format!("/admin/{k}/admin.sock"),"application":p.application,"project":p.workspace,"public":format!("http://127.0.0.1:{}",p.port),"revision":p.revision,"index_digest":p.index,"entry_digest":p.entry,"directory":p.directory});
            if !cfg.linked.is_empty() {
                env["AGENT360_STUDIO_LINKED"] = json!("1");
                env["AGENT360_LOCAL_REPOSITORY"] = json!(cfg.repository);
                for role in ["reader", "writer"] {
                    let service = format!("{k}-{role}");
                    let ipc = format!("{service}-ipc");
                    volume(&mut d, &ipc);
                    volume(&mut d, &service);
                    let mut connector = json!({"command":["studio","connector",role],"network_mode":"none","read_only":true,"cap_drop":["ALL"],"security_opt":["no-new-privileges:true"],"environment":{"SOURCE_REPOSITORY":cfg.repository,"SOURCE_BRANCH":cfg.branch,"SOURCE_ROLE":cfg.linked,"SOURCE_DIRECTORY":p.directory,"SOURCE_PROJECT":p.workspace,"SOURCE_APPLICATION":p.application},"healthcheck":health(json!(["CMD-SHELL",format!("test -S /ipc/{role}.sock")])),"volumes":[mount(&self.root.join(".git"),"/repo/.git",true),mount(&dir.join("studio.bindings.json"),&format!("/repo/{}/studio.bindings.json",p.directory),true),mount(&dir.join("src"),&format!("/repo/{}/src",p.directory),role=="reader"),format!("{ipc}:/ipc"),format!("{service}:/state")]});
                    for field in ["image", "build"] {
                        if !studio[field].is_null() {
                            connector[field] = studio[field].clone()
                        }
                    }

                    studio["depends_on"][&service] = json!({"condition":"service_healthy"});
                    studio["volumes"]
                        .as_array_mut()
                        .unwrap()
                        .push(json!(format!("{ipc}:/admin/{service}:ro")));
                    target[role] = json!(format!("/admin/{service}/{role}.sock"));
                    d["services"][service] = connector;
                }
            }
            harness["environment"] = env;
            d["services"][name] = harness;
            targets[&p.id] = target;
        }
        studio["environment"]["AGENT360_STUDIO_TARGETS"] = json!(targets.to_string());
        d["services"]["studio"] = studio;
        serde_json::to_string_pretty(&d)
            .map(|s| s + "\n")
            .map_err(|_| "Compose serialization failed".into())
    }
}
const CONFIG: &str = "studio.toml";
const YAML: &str = "docker-compose.yaml";
const EDITED: &str =
    "Setup is edited, incompatible or incomplete. Preserve it and choose a clean --path.";
fn load(dir: &Path) -> Res<Plan> {
    let plan: Plan = toml::from_str(&file(&dir.join(CONFIG))?).map_err(|_| EDITED)?;
    check(
        plan.version == 1
            && !plan.projects.is_empty()
            && plan.root.is_absolute()
            && plan.root.canonicalize().ok().as_ref() == Some(&plan.root),
        EDITED,
    )?;
    plan.settings.validate()?;
    check(
        plan.projects.iter().all(|p| {
            valid(&p.id)
                && valid(&p.key)
                && valid(&p.application)
                && (p.directory == "." || p.directory.split('/').all(valid))
                && p.recipe
                    .dockerfile
                    .as_ref()
                    .is_none_or(|f| f.split('/').all(valid))
                && (!p.gtm || p.directory == "apps/examples/gtm-agents")
        }),
        EDITED,
    )?;
    check(
        hash(file(&dir.join(YAML))?) == plan.digest && hash(plan.render()?) == plan.digest,
        EDITED,
    )?;
    Ok(plan)
}
pub fn validated(dir: &Path) -> Res<Plan> {
    check(dir.join(CONFIG).exists(), MISSING)?;
    let old = load(dir)?;
    let fresh = Plan::new(
        old.root.clone(),
        dir,
        old.settings.clone(),
        old.projects.iter().map(|p| p.id.clone()).collect(),
        Some(&old),
    )?;
    check(
        old == fresh,
        "Source identity or bindings changed. Review and run setup --update",
    )?;
    Ok(fresh)
}
pub fn lock(dir: &Path) -> Res<fs::File> {
    let f = fs::File::open(dir).map_err(|_| MISSING)?;
    f.try_lock()
        .map_err(|_| "Another Studio operation holds the setup directory")?;
    Ok(f)
}
fn write(path: &Path, body: &str) -> Res<()> {
    let mut f = fs::File::create_new(path).map_err(|_| EDITED)?;
    f.write_all(body.as_bytes())
        .and_then(|_| f.sync_all())
        .map_err(|_| EDITED.into())
}
fn recover(dir: &Path) -> Res<()> {
    let stage = dir.join(".studio-pending");
    if !stage.exists() {
        return Ok(());
    }
    // Only finish a transaction for which both the old and new byte hashes match.
    let journal: Vec<(String, String)> =
        serde_json::from_str(&file(&stage.join("journal"))?).map_err(|_| EDITED)?;
    check(journal.len() == 2, EDITED)?;
    for (i, k) in [YAML, CONFIG].iter().enumerate() {
        let to = dir.join(k);
        let from = stage.join(k);
        let (old, new) = &journal[i];
        let now = if to.symlink_metadata().is_ok() {
            hash(file(&to)?)
        } else {
            String::new()
        };
        if now == *new {
            if from.exists() {
                check(hash(file(&from)?) == *new, EDITED)?;
                fs::remove_file(from).map_err(|_| EDITED)?;
            }
            continue;
        }
        check(now == *old && hash(file(&from)?) == *new, EDITED)?;
        fs::rename(from, to).map_err(|_| EDITED)?;
    }
    fs::remove_file(stage.join("journal"))
        .and_then(|_| fs::remove_dir(stage))
        .map_err(|_| EDITED.into())
}
pub fn setup(o: Setup) -> Res<()> {
    let settings = Settings {
        slack: o.slack,
        linked: o.linked.unwrap_or_default(),
        branch: o.branch.unwrap_or_default(),
        repository: o.repository.unwrap_or_default(),
        studio_port: o.studio_port,
        api_port: o.api_port,
    };
    settings.validate()?;
    let root = root(o.root.as_deref())?;
    let dir = directory(
        o.selection
            .path
            .as_deref()
            .unwrap_or(&root.join(".agent360/studio")),
    )?;
    let guard = if dir.exists() {
        Some(lock(&dir)?)
    } else {
        None
    };
    recover(&dir)?;
    let prev = if [CONFIG, YAML]
        .iter()
        .any(|p| dir.join(p).symlink_metadata().is_ok())
    {
        Some(load(&dir).map_err(|_| EDITED)?)
    } else {
        None
    };
    if let Some(p) = &prev {
        check(p.root == root, EDITED)?;
    }
    let plan = Plan::new(root, &dir, settings, o.selection.ids, prev.as_ref())?;
    if prev.as_ref() != Some(&plan) {
        if let Some(old) = &prev {
            eprintln!(
                "Selection {:?} → {:?}. Existing volumes will be preserved.",
                old.projects.iter().map(|p| &p.id).collect::<Vec<_>>(),
                plan.projects.iter().map(|p| &p.id).collect::<Vec<_>>()
            );
            check(o.update, "Review setup changes and repeat with --update")?;
        }
        fs::create_dir_all(&dir).map_err(|_| EDITED)?;
        let _lock = match guard {
            Some(g) => g,
            None => lock(&dir)?,
        };
        if prev.is_none() {
            check(
                !dir.join(CONFIG).exists() && !dir.join(YAML).exists(),
                EDITED,
            )?
        }
        let pending = dir.join(".studio-pending");
        fs::create_dir(&pending).map_err(|_| EDITED)?;
        let mut journal = vec![];
        for (name, body) in [
            (YAML, plan.render()?),
            (CONFIG, toml::to_string_pretty(&plan).map_err(|_| EDITED)?),
        ] {
            let old = if prev.is_some() {
                hash(file(&dir.join(name))?)
            } else {
                String::new()
            };
            write(&pending.join(name), &body)?;
            journal.push((old, hash(&body)));
        }
        write(
            &pending.join("journal"),
            &serde_json::to_string(&journal).map_err(|_| EDITED)?,
        )?;
        recover(&dir)?;
    }
    println!(
        "Selected {}\n{}\n{}\nInputs {}\nStack {} has independent volumes. Check existing ports before starting.",
        plan.projects
            .iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        dir.join(CONFIG).display(),
        dir.join(YAML).display(),
        plan.required().into_iter().collect::<Vec<_>>().join(", "),
        plan.stack
    );
    println!(
        "agent360 studio start --path '{}'",
        text(&dir)?.replace('\'', "'\"'\"'")
    );
    Ok(())
}
