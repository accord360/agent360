use super::*;
use agent360_sdk::workspace::Inventory;
use std::io::IsTerminal;
pub(super) const MISSING: &str =
    "No valid saved setup. Run agent360 studio setup or specify --path DIR.";
pub(super) fn valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
pub(super) fn file(p: &Path) -> Res<String> {
    let bad = "Required file unavailable, oversized or unsafe";
    let meta = p.symlink_metadata().map_err(|_| bad)?;
    check(
        meta.is_file() && meta.len() <= 2_097_152 && p.canonicalize().ok().as_deref() == Some(p),
        bad,
    )?;
    #[cfg(unix)]
    check(std::os::unix::fs::MetadataExt::nlink(&meta) == 1, bad)?;
    fs::read_to_string(p).map_err(|_| bad.into())
}
fn manifest(dir: &Path) -> Res<toml::Value> {
    toml::from_str(&file(&dir.join("Cargo.toml"))?).map_err(|_| "Invalid Cargo manifest".into())
}
fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}
pub(super) fn root(explicit: Option<&Path>) -> Res<PathBuf> {
    let cwd = env::current_dir().map_err(|_| MISSING)?;
    let here = explicit
        .unwrap_or(&cwd)
        .canonicalize()
        .map_err(|_| "Source root unavailable")?;
    let declared = here
        .ancestors()
        .find(|p| exists(&p.join("agent360.workspace.toml")));
    if let Some(dir) = declared {
        check(
            explicit.is_none() || dir == here,
            "Use the declared workspace root",
        )?;
        return Ok(dir.into());
    }
    if explicit.is_some() {
        return Ok(here);
    }
    for dir in here.ancestors() {
        if exists(&dir.join("Cargo.toml")) && manifest(dir)?.get("workspace").is_some() {
            return Ok(dir.into());
        }
    }
    here.ancestors()
        .find(|d| exists(&d.join("studio.bindings.json")))
        .map(PathBuf::from)
        .ok_or("No application found. Specify --monorepo-root DIR".into())
}
pub(super) fn directory(path: &Path) -> Res<PathBuf> {
    // Canonicalize the existing ancestor, rejecting redirects in the destination.
    let mut p = env::current_dir().map_err(|_| MISSING)?;
    for c in path.components() {
        use std::path::Component::*;
        match c {
            CurDir => continue,
            ParentDir => {
                p.pop();
            }
            _ => p.push(c),
        }
        if let Ok(meta) = p.symlink_metadata() {
            if meta.is_symlink() && matches!(p.to_str(), Some("/tmp" | "/var")) {
                p = p.canonicalize().map_err(|_| MISSING)?;
            } else {
                check(
                    meta.is_dir(),
                    "Setup path must be a directory without symlinks",
                )?
            }
        }
    }
    text(&p)?;
    Ok(p)
}
pub(super) fn saved(path: Option<&Path>) -> Res<PathBuf> {
    if let Some(p) = path {
        return directory(p);
    }
    let cwd = env::current_dir().map_err(|_| MISSING)?;
    let mut found = vec![cwd];
    if let Ok(p) = root(None) {
        found.push(p.join(".agent360/studio"))
    }
    found.retain(|d| exists(&d.join("studio.toml")));
    found.dedup();
    check(found.len() <= 1, "Ambiguous setups. Specify --path DIR")?;
    directory(&found.pop().ok_or(MISSING)?)
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    pub version: u8,
    pub port: u16,
    pub health: String,
    pub admin: String,
    pub dockerfile: Option<String>,
    pub image: Option<String>,
    #[serde(default)]
    pub services: Vec<String>,
    #[serde(default)]
    pub config: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Project {
    pub id: String,
    pub key: String,
    pub directory: String,
    pub application: String,
    pub workspace: String,
    pub recipe: Recipe,
    pub index: String,
    pub entry: String,
    pub revision: String,
    pub gtm: bool,
    pub port: u16,
}
fn recipe(dir: &Path, meta: &toml::Value, gtm: bool) -> Res<Recipe> {
    if gtm {
        file(&dir.join("Dockerfile"))?;
        return Ok(Recipe {
            version: 1,
            port: 3600,
            health: "/health".into(),
            admin: "/studio-ipc/admin.sock".into(),
            dockerfile: Some("apps/examples/gtm-agents/Dockerfile".into()),
            image: None,
            services: vec!["postgres".into(), "victoria".into()],
            config: vec![
                "AGENT360_EXAMPLE_TOKEN".into(),
                "GEMINI_API_KEY".into(),
                "AGENT360_COMPOSE_POSTGRES_PASSWORD".into(),
            ],
        });
    }
    let bad = "Expected version 1 package.metadata.agent360.studio with a private socket and one Dockerfile or pinned image";
    let r: Recipe = meta
        .get("package")
        .and_then(|p| p.get("metadata"))
        .and_then(|p| p.get("agent360"))
        .and_then(|p| p.get("studio"))
        .ok_or(bad)?
        .clone()
        .try_into()
        .map_err(|_| bad)?;
    check(
        r.version == 1
            && r.port > 0
            && r.admin == "/studio-ipc/admin.sock"
            && r.health.starts_with('/')
            && r.health[1..].split('/').all(valid),
        bad,
    )?;
    match (&r.dockerfile, &r.image) {
        (Some(f), None) if f.split('/').all(valid) => {
            file(&dir.join(f))?;
        }
        (None, Some(s))
            if s.split_once("@sha256:").is_some_and(|(n, d)| {
                n.split('/').all(valid) && d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit())
            }) => {}
        _ => return Err(bad.into()),
    }
    for s in &r.services {
        check(
            matches!(s.as_str(), "postgres" | "victoria"),
            "Unsupported service dependency. Choose postgres or victoria",
        )?
    }
    let mut names = BTreeSet::new();
    for k in &r.config {
        check(
            names.insert(k)
                && !k.starts_with("AGENT360_STUDIO_")
                && !k.starts_with("DOCKER_")
                && !k.starts_with("COMPOSE_")
                && !k.is_empty()
                && k.len() <= 80
                && k.as_bytes()[0].is_ascii_uppercase()
                && k.bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                && !matches!(k.as_str(), "PATH" | "HOME" | "DOCKER_HOST" | "LD_PRELOAD"),
            "Invalid configuration name",
        )?
    }
    Ok(r)
}
fn project(
    root: &Path,
    relative: &str,
    selection: Option<&agent360_sdk::workspace::Selection>,
) -> Res<Project> {
    let dir = if relative == "." {
        root.to_owned()
    } else {
        root.join(relative)
    };
    let meta = manifest(&dir)?;
    check(
        meta.get("dependencies")
            .and_then(|d| d.get("agent360-sdk"))
            .is_some(),
        "Expected an Agent360 SDK application",
    )?;
    let raw = file(&dir.join("studio.bindings.json"))?;
    let map: agent360_sdk::ProjectSources =
        serde_json::from_str(&raw).map_err(|_| "Invalid SDK source map")?;
    let app = &map.project;
    let entry = "src/agent360_src/project.rs";
    let source = file(&dir.join(entry))?;
    check(
        valid(app)
            && !source.trim().is_empty()
            && map.version == 2
            && map
                .components
                .get(&format!("application/{app}"))
                .is_some_and(|v| v == &[entry])
            && map
                .components
                .keys()
                .filter(|k| k.starts_with("application/"))
                .count()
                == 1,
        "Invalid SDK project binding",
    )?;
    for path in map.components.values().flatten() {
        check(
            path.starts_with("src/") && path.split('/').all(valid),
            "Invalid mapped source path",
        )?;
        file(&dir.join(path))?;
    }
    let gtm = relative == "apps/examples/gtm-agents"
        && app == "gtm-agents-demo"
        && meta["package"]["name"].as_str() == Some("agent360-gtm-agents");
    let id =
        selection
            .map(|s| s.binding.id.as_str())
            .unwrap_or(if gtm { "gtm-agents" } else { app });
    check(valid(id), "Invalid project selector")?;
    let recipe = recipe(&dir, &meta, gtm)?;
    let revision = selection.map(|s| s.revision.clone()).unwrap_or_default();
    Ok(Project {
        id: id.into(),
        key: id.to_ascii_lowercase().replace(['_', '.'], "-"),
        directory: relative.into(),
        application: app.clone(),
        workspace: if selection.is_some() { id } else { "default" }.into(),
        recipe,
        index: hash(raw),
        entry: hash(source),
        revision,
        gtm,
        port: 0,
    })
}
pub(super) fn inventory(root: &Path) -> Res<(Vec<Project>, bool)> {
    text(root)?;
    let mut projects = vec![];
    let mut explicit = false;
    if exists(&root.join("agent360.workspace.toml"))
        || env::var_os("AGENT360_PROJECT_BINDINGS").is_some()
        || env::var_os("AGENT360_WORKSPACE_ROOT").is_some()
    {
        let denied = "Workspace requires matching AGENT360_WORKSPACE_ROOT and authorized AGENT360_PROJECT_BINDINGS";
        check(
            env::var_os("AGENT360_WORKSPACE_ROOT")
                .map(PathBuf::from)
                .and_then(|p| p.canonicalize().ok())
                .as_deref()
                == Some(root),
            denied,
        )?;
        let inv = Inventory::configured().map_err(|_| denied)?.ok_or(denied)?;
        explicit = inv.select(None).is_err();
        for grant in &inv.projects {
            projects.push(project(root, &grant.binding.root, Some(grant))?)
        }
    } else if exists(&root.join("studio.bindings.json")) {
        projects.push(project(root, ".", None)?)
    } else {
        let examples = root.join("apps/examples");
        check(
            examples.canonicalize().ok().as_ref() == Some(&examples),
            "Missing apps/examples or standalone SDK project",
        )?;
        for entry in fs::read_dir(&examples).map_err(|_| MISSING)? {
            let p = entry.map_err(|_| MISSING)?.path();
            if exists(&p.join("studio.bindings.json")) || exists(&p.join("Cargo.toml")) {
                projects.push(project(
                    root,
                    text(p.strip_prefix(root).map_err(|_| MISSING)?)?,
                    None,
                )?)
            }
        }
    }
    projects.sort_by(|a, b| a.id.cmp(&b.id));
    let mut keys = BTreeSet::new();
    for p in &projects {
        check(
            keys.insert(&p.key),
            "Duplicate or colliding project selectors",
        )?;
    }
    check(!projects.is_empty(), "No supported application found")?;
    Ok((projects, explicit))
}
pub(super) fn select(all: Vec<Project>, mut ids: Vec<String>, explicit: bool) -> Res<Vec<Project>> {
    if ids.is_empty() && (explicit || all.len() > 1) {
        check(
            std::io::stdin().is_terminal(),
            "Select one or more projects with --project ID",
        )?;
        eprintln!(
            "Select project IDs separated by spaces from {}",
            all.iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).map_err(|_| MISSING)?;
        ids = line.split_whitespace().map(str::to_string).collect();
        check(!ids.is_empty(), "Select at least one --project ID")?;
    }
    if ids.is_empty() {
        return Ok(all);
    }
    let chosen: Vec<_> = all.into_iter().filter(|p| ids.contains(&p.id)).collect();
    check(
        chosen.len() == ids.len(),
        "Unknown, unauthorized or repeated --project ID",
    )?;
    Ok(chosen)
}
