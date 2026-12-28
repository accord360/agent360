use super::*;
use agent360_sdk::sources::{validate_source_fields, validate_source_text};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    os::unix::fs::MetadataExt,
    path::{Component, Path},
};
mod creation;
mod journal;
mod settings;
use creation::ENTRY;

pub(super) struct Writer {
    root: PathBuf,
    directory: String,
    repository: String,
    target: String,
    settings_branch: Option<String>,
    role: String,
    application: String,
    project: String,
    db: Connection,
}
fn io<T>(r: std::io::Result<T>) -> Result<T> {
    r.map_err(|_| STALE)
}
fn sql<T>(r: rusqlite::Result<T>) -> Result<T> {
    r.map_err(|_| OFFLINE)
}
fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key].as_str().filter(|s| !s.is_empty()).ok_or(INVALID)
}
fn digest(bytes: &str) -> String {
    use std::fmt::Write;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            write!(&mut s, "{b:02x}").unwrap();
            s
        })
}
fn hash(v: Value) -> String {
    digest(&v.to_string())
}
fn safe(text: &str) -> Result<()> {
    validate_source_text(text).map_err(|_| DENIED)
}
fn relative(s: &str) -> bool {
    !s.contains(['\\', '\0', '\n', ':'])
        && !s.is_empty()
        && Path::new(s)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        && s.split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.'))
}
fn private_file(base: &Path, path: &str) -> Result<PathBuf> {
    require(
        relative(path)
            && (path == "studio.bindings.json"
                || path.starts_with("src/agent360_src/")
                    && [".rs", ".md", ".json"].iter().any(|x| path.ends_with(x))),
    )?;
    let full = base.join(path);
    let parent = full.parent().ok_or(DENIED)?;
    if !parent.exists() && parent == base.join("src/agent360_src/triggers") {
        let p = parent.parent().ok_or(DENIED)?;
        require(io(p.canonicalize())? == p)?;
    } else {
        require(io(parent.canonicalize())? == parent)?;
    }
    Ok(full)
}
fn read(base: &Path, path: &str) -> Result<Option<String>> {
    let data = raw(base, path)?;
    if let Some(text) = &data
        && path != "studio.bindings.json"
    {
        safe(text)?;
    }
    Ok(data)
}
// Hash every verified registration, including credential *references*. Only
// read() can return source text through a browser-facing review.
fn raw(base: &Path, path: &str) -> Result<Option<String>> {
    let p = private_file(base, path)?;
    match p.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        md => {
            let md = io(md)?;
            require(md.is_file() && md.nlink() == 1 && md.len() <= 524288)?;
            let text = io(fs::read_to_string(p))?;

            Ok(Some(text))
        }
    }
}
fn valid_fields(schema: &Value, data: &Value) -> Result<()> {
    validate_source_fields(schema, data).map_err(|_| Code::UNPROCESSABLE_ENTITY)
}
fn validate(entries: &Value, key: &str, f: &Value, next: &str) -> Result<()> {
    let d = &entries[key];
    let path = field(f, "path")?;
    let text = field(f, "text")?;
    require(
        !next.trim().is_empty() && next.len() <= 32768 && next != text && d["read_only"].is_null(),
    )?;
    safe(next)?;
    match field(d, "writer")? {
        "markdown" => require(path.ends_with(".md")),
        "rust" => require(path.ends_with(".rs")),
        "route-pair" => {
            let p = &d["pair"];
            let lines: Vec<_> = text.split('\n').collect();
            let idx = p["line"]
                .as_u64()
                .and_then(|n| n.checked_sub(1))
                .ok_or(INVALID)? as usize;
            let line = *lines.get(idx).ok_or(STALE)?;
            let current = field(p, "destination")?;
            require(
                line.trim()
                    == format!("triggered_workflow({} => {current});", field(p, "trigger")?),
            )?;
            for v in p["choices"].as_object().ok_or(DENIED)?.values() {
                let symbol = v.as_str().ok_or(DENIED)?;
                require(
                    symbol
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
                )?;
                let edited = line.replace(&format!("=> {current});"), &format!("=> {symbol});"));
                let mut attempt = lines.clone();
                attempt[idx] = &edited;
                if attempt.join("\n") == next {
                    return Ok(());
                }
            }
            Err(DENIED)
        }
        writer @ ("json" | "settings") if path.ends_with(".json") => {
            let new: Value = serde_json::from_str(next).map_err(|_| INVALID)?;
            require(new.is_object())?;
            safe(&new.to_string())?;
            if writer == "json" {
                if d["schema"]["properties"].is_object() {
                    valid_fields(&d["schema"], &new)?;
                }
                return Ok(());
            }
            let old: Value = serde_json::from_str(text).map_err(|_| INVALID)?;
            let rules = &entries["configuration/defaults"]["schema"]["properties"];
            let owners = f["owners"].as_array().ok_or(INVALID)?;
            require(owners.contains(&json!("configuration/defaults")))?;
            for k in old
                .as_object()
                .ok_or(INVALID)?
                .keys()
                .chain(new.as_object().unwrap().keys())
            {
                if old.get(k) != new.get(k) {
                    require(
                        (key == "configuration/defaults" || key == k)
                            && owners.contains(&json!(k))
                            && new.get(k).is_some(),
                    )?;
                    valid_fields(&rules[k]["schema"], &new[k])?
                }
            }
            Ok(())
        }
        _ => Err(DENIED),
    }
}
impl Writer {
    pub(super) fn new() -> Result<Self> {
        let get = |k| var(k).ok_or(DENIED);
        let directory = get("SOURCE_DIRECTORY")?;
        require(directory == "." || relative(&directory))?;
        let role = get("SOURCE_ROLE")?;
        require(matches!(
            role.as_str(),
            "author" | "creator" | "prompt" | "reviewer" | "settings"
        ))?;
        let db = journal::open(Path::new("/state/local.sqlite"))?;
        Ok(Self {
            root: PathBuf::from("/repo"),
            directory,
            target: get("SOURCE_BRANCH")?,
            settings_branch: var("SOURCE_SETTINGS_BRANCH"),
            role,
            application: get("SOURCE_APPLICATION")?,
            project: get("SOURCE_PROJECT")?,
            repository: get("SOURCE_REPOSITORY")?,
            db,
        })
    }
    fn prefix(&self) -> String {
        if self.directory == "." {
            String::new()
        } else {
            format!("{}/", self.directory)
        }
    }
    fn base(&self) -> PathBuf {
        self.root.join(self.prefix())
    }
    fn git(&self, args: &[&str]) -> Result<String> {
        let out = io(std::process::Command::new("git")
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", var("PATH").unwrap_or_default())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_LITERAL_PATHSPECS", "1")
            .args([
                "-c",
                &format!("safe.directory={}", self.root.display()),
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.untrackedCache=false",
            ])
            .args(args)
            .output())?;
        require(out.status.success() && out.stdout.len() <= 2 << 20)?;
        String::from_utf8(out.stdout).map_err(|_| STALE)
    }
    fn heads(&self) -> Result<(String, String)> {
        let commit = self.git(&["rev-parse", "--verify", "HEAD^{commit}"])?;
        let branch = self.git(&["rev-parse", "--abbrev-ref", "HEAD"])?;
        Ok((commit.trim().to_owned(), branch.trim().to_owned()))
    }
    fn context(&self, c: &Value) -> Result<Value> {
        require(
            c["tenant"] == "local"
                && c["environment"] == "development"
                && c["application"] == self.application
                && c["project"] == self.project
                && (c["author"] == true || self.role == "reviewer"),
        )?;
        let config = self.git(&[
            "config",
            "--local",
            "--no-includes",
            "--name-only",
            "--list",
        ])?;
        require(
            !config.lines().any(|k| {
                ["filter.", "include", "core.worktree", "core.attributesfile"]
                    .iter()
                    .any(|v| k.to_ascii_lowercase().starts_with(v))
            }) && Path::new(self.git(&["rev-parse", "--show-toplevel"])?.trim()) == self.root,
        )?;
        let grants: Value =
            serde_json::from_str(&var("SOURCE_ROUTE_TARGETS").unwrap_or_else(|| "{}".into()))
                .map_err(|_| DENIED)?;
        let sources = &c["sources"];
        let descriptors = sources["entries"].as_object().ok_or(DENIED)?;
        let base = self.base();
        let prefix = self.prefix();
        let index = read(&base, "studio.bindings.json")?.ok_or(STALE)?;
        let map: Value = serde_json::from_str(&index).map_err(|_| STALE)?;
        require(
            map["version"] == 2
                && map["project"] == self.application
                && sources["version"] == 2
                && sources["project"] == self.application
                && sources["index_digest"] == digest(&index),
        )?;
        for (key, files) in map["components"].as_object().ok_or(STALE)? {
            require(sources["entries"][key]["files"][0]["path"] == files[0])?;
        }
        let (commit, branch) = self.heads()?;
        let writable = branch == self.target
            && branch != "HEAD"
            && !matches!(self.role.as_str(), "reviewer" | "settings")
            && c["author"] == true;
        let mut paths = json!({});
        let mut blocked = json!({});
        let mut writers = json!({});
        let mut pairs = json!({});
        let mut available = true;
        let mut cache = BTreeMap::new();
        for (k, d) in descriptors {
            let mut visible = vec![];
            for f in d["files"].as_array().ok_or(DENIED)? {
                let path = field(f, "path")?;
                let owners = f["owners"].as_array().ok_or(DENIED)?;
                require(
                    owners.contains(&json!(k))
                        && owners.iter().all(|o| {
                            o.as_str()
                                .and_then(|owner| descriptors.get(owner))
                                .and_then(|other| other["files"].as_array())
                                .is_some_and(|files| {
                                    files.iter().any(|file| {
                                        file["path"] == path && file["digest"] == f["digest"]
                                    })
                                })
                        }),
                )?;
                let current = cache
                    .entry(path)
                    .or_insert_with(|| raw(&base, path).ok().flatten().map(|s| digest(&s)));
                if current.as_ref().is_none_or(|h| f["digest"] != *h) {
                    available = false;
                    blocked[k] = json!("Rebuild the application to refresh this source.");
                }
                if self.role == "settings" {
                    continue;
                }
                if matches!(self.role.as_str(), "creator" | "prompt")
                    && !(path.ends_with(".md")
                        && owners
                            .iter()
                            .all(|o| o.as_str().is_some_and(|s| s.starts_with("prompt/"))))
                {
                    continue;
                }
                visible.push(format!("{prefix}{path}"));
            }
            if visible.is_empty() {
                continue;
            }
            paths[k] = json!(visible);
            writers[k] = d["writer"].clone();
            if d["pair"].is_object() {
                let route: Value = serde_json::from_str(k.strip_prefix("route/").ok_or(DENIED)?)
                    .map_err(|_| DENIED)?;
                let mut pair = d["pair"].clone();
                let approved = grants[route[0].as_str().ok_or(DENIED)?].as_array();
                let choices = pair["choices"].as_object_mut().ok_or(DENIED)?;
                choices.retain(|id, _| {
                    approved.is_some_and(|a| a.contains(&json!(id))) && d["pair"]["workflow"] != *id
                });
                if choices.is_empty() || !route[1].is_null() {
                    blocked[k] = json!("An explicit route grant is required.");
                } else {
                    pairs[k] = pair;
                }
            }
            if d["writer"].is_null() || !d["read_only"].is_null() {
                blocked[k] = json!("Read-only source");
            }
        }
        let tracked = self.git(&[
            "ls-files",
            "--stage",
            "-z",
            "--",
            &format!("{prefix}src"),
            &format!("{prefix}studio.bindings.json"),
        ])?;
        let status = self.git(&[
            "status",
            "--porcelain=v1",
            "--no-renames",
            "-z",
            "-uall",
            "--",
            &format!("{prefix}src"),
            &format!("{prefix}studio.bindings.json"),
        ])?;
        let mut changes = vec![];
        for item in status.split('\0').filter(|s| !s.is_empty()) {
            let code = item.get(..2).ok_or(STALE)?;
            let path = item.get(3..).ok_or(STALE)?;
            if !paths
                .as_object()
                .unwrap()
                .values()
                .any(|v| v.as_array().is_some_and(|a| a.contains(&json!(path))))
            {
                continue;
            }
            for (yes, state) in [
                (code == "??", "untracked"),
                (code != "??" && !code.starts_with(' '), "staged"),
                (code != "??" && !code.ends_with(' '), "unstaged"),
            ] {
                if yes {
                    changes.push(json!({"path":path,"state":state,"kind":code.trim()}))
                }
            }
        }
        let owner = format!("application/{}", self.application);
        let create = writable
            && matches!(self.role.as_str(), "creator" | "author")
            && available
            && sources["entries"][owner]["files"][0]["path"] == ENTRY;
        // A settings grant must never make generic paths writable.
        let can_configure = (writable && self.role == "author")
            || ((self.settings_branch.as_ref() == Some(&branch)
                || self.role == "settings" && branch == self.target)
                && branch != "HEAD"
                && c["author"] == true
                && self.role != "reviewer");
        let mut agent_settings = json!({});
        if can_configure && available {
            for key in descriptors.keys().filter(|key| key.starts_with("agent/")) {
                if let Ok((settings, _)) = self.agent_settings(&sources["entries"], key, None) {
                    agent_settings[key] = settings;
                }
            }
        }
        let identity = hash(json!([
            self.settings_branch,
            self.target,
            self.project,
            self.directory,
            self.repository,
            self.role,
            branch,
            commit,
            c["revision"],
            c["generation"],
            sources,
            tracked,
            status,
            cache
        ]));
        Ok(
            json!({"identity":identity,"repository":self.repository,"directory":self.directory,"branch":branch,"target":self.target,"commit":commit,"changes":changes,"paths":paths,"writers":writers,"blocked":blocked,"pairs":pairs,"writable":writable,"createRust":create,"agentSettings":agent_settings,"settingsGranted":can_configure,"sourceCurrent":available}),
        )
    }

    fn source_file(&self, path: &str, owners: &Value) -> Result<Value> {
        let p = path.strip_prefix(&self.prefix()).ok_or(DENIED)?;
        let text = read(&self.base(), p)?;
        Ok(json!({"path":path,"id":hash(json!([path,owners])),"text":text,"owners":owners}))
    }
    fn create(
        &self,
        c: &Value,
        config: &Value,
        context: &Value,
    ) -> Result<(Vec<Value>, Vec<Value>)> {
        require(
            context["createRust"] == true
                && config.get("edits").is_none()
                && config.get("operation").is_none(),
        )?;
        let owner = format!("application/{}", self.application);
        let entries = &c["sources"]["entries"];
        let descriptor = &entries[&owner]["files"][0];
        let before = read(&self.base(), ENTRY)?.ok_or(STALE)?;
        require(descriptor["digest"] == digest(&before))?;
        let changes = creation::generate(&config["creation"], entries, &before)?;
        let mut files = vec![];
        let mut diff = vec![];
        let tracked = self.git(&["ls-files", "-z", "--", &format!("{}src", self.prefix())])?;
        for (file, next) in changes {
            let path = format!("{}{file}", self.prefix());
            let existing = file == ENTRY;
            let owners = if existing {
                descriptor["owners"].clone()
            } else {
                json!(["studio/create"])
            };
            let f = self.source_file(&path, &owners)?;
            if existing {
                require(f["text"] == before)?
            } else {
                if !f["text"].is_null()
                    || tracked.split('\0').any(|p| p.eq_ignore_ascii_case(&path))
                {
                    return Err(STALE);
                }
                let p = private_file(&self.base(), &file)?;
                if let Some(dir) = p.parent().filter(|p| p.exists()) {
                    for e in io(fs::read_dir(dir))? {
                        if io(e)?
                            .file_name()
                            .to_string_lossy()
                            .eq_ignore_ascii_case(p.file_name().unwrap().to_str().ok_or(INVALID)?)
                        {
                            return Err(STALE);
                        }
                    }
                }
            }
            files.push(f.clone());
            let mut change = f;
            change["next"] = json!(next);
            change["kind"] = json!(if existing { "modified" } else { "added" });
            diff.push(change);
        }
        // Register only after the new modules exist.
        diff.sort_by_key(|f| f["kind"] == "modified");
        Ok((files, diff))
    }
    pub(super) fn execute(&mut self, data: Value) -> Result<Value> {
        let c = &data["caller"];
        let req = &data["request"];
        let action = field(req, "action")?;
        let comparison = matches!(action, "compare" | "commit-comparison");
        let actor = hash(json!(field(c, "actor")?));
        let session = field(c, "session")?;
        let tenant = hash(json!([
            c["tenant"],
            c["environment"],
            c["project"],
            c["application"]
        ]));
        let scope = hash(json!([tenant, self.root, self.repository, self.directory]));
        let context = self.context(c)?;
        journal::clean(&self.db)?;
        if action == "git-status" {
            return Ok(context);
        }
        let key = field(req, "key")?;
        let config = &req["config"];
        let slot = hash(json!([scope, actor, key, context["branch"]]));
        let slot = if comparison {
            hash(json!([slot, "developer-preview"]))
        } else {
            slot
        };
        let mut draft = journal::draft(&self.db, &slot)?;
        let mut result = json!({"context":context});
        let mut diff = vec![];
        let base;
        let settings_key = key
            .strip_prefix("studio/settings/")
            .map(|id| format!("agent/{id}"));
        if let Some(agent_key) = &settings_key {
            require(matches!(action, "git-review" | "git-apply"))?;
            base = field(&context, "identity")?.to_owned();
            if config["base"] != base {
                return Err(STALE);
            }
            require(context["agentSettings"][agent_key].is_object())?;
            (_, diff) = self.agent_settings(&c["sources"]["entries"], agent_key, Some(config))?;
        } else if key == "studio/create" {
            require(matches!(action, "git-review" | "git-apply"))?;
            base = field(&context, "identity")?.to_owned();
            if config["base"] != base {
                return Err(STALE);
            }
            let (files, changes) = self.create(c, config, &context)?;
            diff = changes;
            result["files"] = json!(files);
        } else {
            let entries = &c["sources"]["entries"];
            let mut files = vec![];
            for path in context["paths"][key].as_array().ok_or(DENIED)? {
                let path = path.as_str().ok_or(DENIED)?;
                let d = entries[key]["files"]
                    .as_array()
                    .ok_or(DENIED)?
                    .iter()
                    .find(|f| f["path"].as_str() == path.strip_prefix(&self.prefix()))
                    .ok_or(DENIED)?;
                let file = self.source_file(path, &d["owners"])?;
                require(!file["text"].is_null())?;
                files.push(file);
            }
            base = hash(json!([context["identity"], files]));
            result["files"] = json!(files);
            result["base"] = json!(base);
            if action == "git-open" {
                if !draft.is_null() {
                    if draft["base"] != base {
                        draft["base"] = json!("stale");
                    }
                    result["draft"] = draft;
                }
                return Ok(result);
            }
            require(context["writable"] == true)?;
            if config["base"] != base || (!comparison && config["revision"] != draft["revision"]) {
                return Err(STALE);
            }
            if action == "git-discard" {
                journal::save(
                    &self.db,
                    &slot,
                    &scope,
                    &actor,
                    &context,
                    "discarded",
                    &Value::Null,
                )?;
                return Ok(result);
            }
            require(
                context["blocked"][key].is_null()
                    && (comparison || matches!(action, "git-save" | "git-review" | "git-apply")),
            )?;
            if comparison {
                draft =
                    json!({"base":base,"revision":hash(config.clone()),"edits":config["edits"]});
            }
            if action == "git-save" {
                require(config["operation"].is_null())?;
                draft = json!({"base":base,"revision":random(),"edits":config["edits"]});
            }
            if draft["base"] != base {
                return Err(STALE);
            }
            let edits = draft["edits"].as_array().ok_or(INVALID)?;
            require((1..=16).contains(&edits.len()))?;
            let mut used = std::collections::BTreeSet::new();
            for edit in edits {
                let id = field(edit, "id")?;
                require(used.insert(id))?;
                let mut file = files.iter().find(|v| v["id"] == id).ok_or(DENIED)?.clone();
                let mut next = field(edit, "next")?.to_owned();
                if field(&file, "text")?.contains("\r\n") {
                    next = next.replace("\r\n", "\n").replace('\n', "\r\n");
                }
                if entries[key]["writer"] == "route-pair" {
                    let mut scoped = entries.clone();
                    scoped[key]["pair"] = context["pairs"][key].clone();
                    validate(&scoped, key, &file, &next)?;
                } else {
                    validate(entries, key, &file, &next)?;
                }
                file["next"] = json!(next);
                file["kind"] = json!("modified");
                diff.push(file);
            }
            result["draft"] = draft.clone();
            if action == "git-save" {
                journal::save(&self.db, &slot, &scope, &actor, &context, "draft", &draft)?;
                return Ok(result);
            }
        }
        let signature = hash(json!([
            scope, actor, session, key, base, draft, config, diff
        ]));
        if matches!(action, "git-review" | "compare") {
            let ticket = journal::issue(&self.db, &signature)?;
            result["ticket"] = json!(ticket);
            result["base"] = json!(base);
            result["diff"] = json!(diff);
            journal::save(
                &self.db, &slot, &scope, &actor, &context, "reviewed", &draft,
            )?;
            return Ok(result);
        }
        journal::claim(
            &mut self.db,
            field(req, "ticket")?,
            &signature,
            &scope,
            &diff,
        )?;
        self.apply(&diff, &context, settings_key.is_some())?;
        journal::finish(&mut self.db, &slot, &scope, &actor, &context)?;
        Ok(json!({"saved":true}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PROMPT: &str = "src/agent360_src/agents/prompts/guide.md";
    struct Repo {
        w: Writer,
        c: Value,
    }
    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.w.root);
        }
    }
    impl Repo {
        fn new(role: &str) -> Self {
            let dir = env::temp_dir().join(random());
            fs::create_dir_all(dir.join("src/agent360_src/agents/prompts")).unwrap();
            fs::create_dir(dir.join("src/agent360_src/workflows")).unwrap();
            let root = dir.canonicalize().unwrap();
            let db = journal::open(&root.join("state.sqlite")).unwrap();
            let w = Writer {
                db,
                root,
                role: role.into(),
                project: "default".into(),
                application: "fixture".into(),
                target: "main".into(),
                settings_branch: None,
                repository: "example/fixture".into(),
                directory: ".".into(),
            };
            w.git(&["init", "-b", "main"]).unwrap();
            let initial = "use super::agents::guide::guide;\nfn build() {\n    agent360_sdk::project! { APP;\n        agent(guide);\n    }\n}\n";
            let index=json!({"version":2,"project":"fixture","components":{"application/fixture":[ENTRY],"prompt/guide":[PROMPT]}}).to_string();
            for (p, data) in [
                (ENTRY, initial),
                (PROMPT, "hello\n"),
                ("studio.bindings.json", &index),
            ] {
                fs::write(w.root.join(p), data).unwrap();
            }
            w.git(&["add", "src", "studio.bindings.json"]).unwrap();
            w.git(&[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=a@example.invalid",
                "-c",
                "commit.gpgSign=false",
                "commit",
                "-m",
                "test",
            ])
            .unwrap();
            fs::write(w.root.join("notes"), "unrelated").unwrap();
            w.git(&["add", "notes"]).unwrap();
            let c = json!({"actor":"viewer","tenant":"local","session":"opaque","project":"default","application":"fixture","author":true,"environment":"development","generation":1,"sources":{"project":"fixture","version":2,"index_digest":digest(&index),"entries":{
            "application/fixture":{"files":[{"path":ENTRY,"digest":digest(initial),"owners":["application/fixture"]}],"writer":"rust"},
            "prompt/guide":{"files":[{"path":PROMPT,"digest":digest("hello\n"),"owners":["prompt/guide"]}],"writer":"markdown"},
            "model-choice/simple":{"files":[]},
            "agent/guide":{"files":[]}
            }}});
            Self { w, c }
        }
        fn call(
            &mut self,
            key: &str,
            action: &str,
            config: &Value,
            ticket: &Value,
        ) -> Result<Value> {
            self.w.execute(json!({"caller":self.c,"request":{"key":key,"action":action,"ticket":ticket,"config":config}}))
        }
        fn reload(&mut self) {
            self.w.db = journal::open(&self.w.root.join("state.sqlite")).unwrap();
        }
    }

    #[test]
    fn settings_can_raise_a_previously_lowered_budget_within_the_source_range() {
        let repo = Repo::new("settings");
        let source = r#"#[agent360_sdk::agent(name = GUIDE)]
fn guide()-> LlmAgent { LlmAgent::new("Guide").model_profile("simple").settings(defaults()) }"#;
        let values = json!({"name":"Guide","max_model_calls":3});
        let schema = json!({"properties":{"name":{"type":"string"},"max_model_calls":{"type":"integer","minimum":1,"maximum":3}}});
        let agent = "agent/guide";
        let defaults = "configuration/defaults";
        let limits = "settings/limits";
        let file = |path: &str, text: &str, owners: Value| {
            fs::write(repo.w.root.join(path), text).unwrap();
            json!({"path":path,"digest":digest(text),"owners":owners})
        };
        let rust = file("src/agent360_src/agents/guide.rs", source, json!([agent]));
        let settings = file(
            "src/agent360_src/studio.json",
            &json!({agent:values}).to_string(),
            json!([defaults, agent]),
        );
        let calls = file(
            "src/agent360_src/limits.json",
            r#"{"guide":3,"other":4}"#,
            json!([limits]),
        );
        let entries = json!({
            agent:{"files":[rust,settings],"schema":schema,"registered":true,"writer":"rust","dependencies":[limits]},
            defaults:{"files":[settings],"schema":{"properties":{agent:{"default":values,"schema":schema}}},"writer":"settings"},
            limits:{"files":[calls],"schema":{"properties":{"guide":{"type":"integer","minimum":1,"maximum":8},"other":{"type":"integer"}}},"writer":"json"}
        });
        let edit = |n: u64| {
            repo.w.agent_settings(&entries,agent,Some(&json!({"base":"test","model":"simple","values":{"name":"Guide","max_model_calls":n}})))
        };
        let (meta, changes) = edit(8).unwrap();
        assert_eq!(meta["limits"]["maximum"], 8);
        assert_eq!(changes.len(), 2);
        let updated: Value = serde_json::from_str(changes[0]["next"].as_str().unwrap()).unwrap();
        assert_eq!(updated, json!({"guide":8,"other":4}));
        assert!(edit(9).is_err());
    }

    #[test]
    fn settings_grant_is_branch_scoped_typed_and_single_use() {
        let mut r = Repo::new("creator");
        const KEY: &str = "studio/settings/guide";
        const FILE: &str = "src/agent360_src/agents/guide.rs";
        let source = r#"#[agent360_sdk::agent(name = GUIDE)]
fn guide() -> Result<LlmAgent> {
    Ok(LlmAgent::new("Guide")
        .model_profile("simple")
        .approve_profile("fast"))
}
// LlmAgent::new("Guide") in a comment must stay untouched.
"#;
        fs::write(r.w.root.join(FILE), source).unwrap();
        let entries = &mut r.c["sources"]["entries"];
        entries["agent/guide"] = json!({"registered":true,"writer":"rust","files":[{"path":FILE,"digest":digest(source),"owners":["agent/guide"]}]});
        entries["model-choice/fast"] = json!({"files":[]});
        entries["model/guide"] = json!({"files":[],"schema":{"profiles":{"eligible":[{"key":"simple"},{"key":"fast"}]}}});
        let status = r.w.context(&r.c).unwrap();
        assert!(status["agentSettings"]["agent/guide"].is_null());
        r.w.target = "creation-only".into();
        r.w.settings_branch = Some("main".into());
        let status = r.w.context(&r.c).unwrap();
        assert_eq!(status["writable"], false);
        assert_eq!(status["createRust"], false);
        assert_eq!(
            status["agentSettings"]["agent/guide"]["values"]["name"],
            "Guide"
        );
        assert!(
            r.call("agent/guide", "git-open", &Value::Null, &Value::Null)
                .is_err()
        );
        let cfg =
            json!({"base":status["identity"],"model":"fast","values":{"name":"Team \"Guide\" 🧭"}});
        let mut bad = cfg.clone();
        bad["model"] = json!("other");
        assert!(r.call(KEY, "git-review", &bad, &Value::Null).is_err());
        let mut bad = cfg.clone();
        bad["edits"] = json!([{"next":"malicious"}]);
        assert!(r.call(KEY, "git-review", &bad, &Value::Null).is_err());
        let review = r.call(KEY, "git-review", &cfg, &Value::Null).unwrap();
        assert_eq!(fs::read_to_string(r.w.root.join(FILE)).unwrap(), source);
        let ticket = &review["ticket"];
        let mut tampered = cfg.clone();
        tampered["values"]["name"] = json!("Unreviewed");
        assert!(r.call(KEY, "git-apply", &tampered, ticket).is_err());
        r.w.settings_branch = Some("elsewhere".into());
        assert!(r.call(KEY, "git-apply", &cfg, ticket).is_err());
        r.w.settings_branch = Some("main".into());
        fs::write(r.w.root.join(FILE), "changed").unwrap();
        assert!(r.call(KEY, "git-apply", &cfg, ticket).is_err());
        fs::write(r.w.root.join(FILE), source).unwrap();
        r.call(KEY, "git-apply", &cfg, ticket).unwrap();
        let next = fs::read_to_string(r.w.root.join(FILE)).unwrap();
        assert_eq!(review["diff"][0]["next"], next);
        assert!(next.contains(".prefer_profile(\"fast\")"));
        assert!(next.contains("// LlmAgent::new(\"Guide\")"));
        assert!(r.call(KEY, "git-apply", &cfg, ticket).is_err());
        assert_eq!(
            r.w.git(&["diff", "--cached", "--name-only"])
                .unwrap()
                .trim(),
            "notes"
        );
    }

    #[test]
    fn local_draft_review_restart_and_replay() {
        let mut r = Repo::new("prompt");
        let key = "prompt/guide";
        let x = r.call(key, "git-open", &Value::Null, &Value::Null).unwrap();
        assert_eq!(x["context"]["createRust"], false);
        assert!(
            r.call(
                "application/fixture",
                "git-open",
                &Value::Null,
                &Value::Null
            )
            .is_err()
        );
        let patch =
            json!({"base":x["base"],"edits":[{"id":x["files"][0]["id"],"next":"new prompt\n"}]});
        let saved = r.call(key, "git-save", &patch, &Value::Null).unwrap();
        r.reload();
        let fresh = r.call(key, "git-open", &Value::Null, &Value::Null).unwrap();
        assert_eq!(fresh["draft"], saved["draft"]);
        let cfg = json!({"base":fresh["base"],"revision":fresh["draft"]["revision"]});
        let review = r.call(key, "git-review", &cfg, &Value::Null).unwrap();
        r.reload();
        r.c["session"] = json!("another");
        assert!(r.call(key, "git-apply", &cfg, &review["ticket"]).is_err());
        r.c["session"] = json!("opaque");
        r.call(key, "git-apply", &cfg, &review["ticket"]).unwrap();
        assert_eq!(read(&r.w.root, PROMPT).unwrap().unwrap(), "new prompt\n");
        assert!(r.call(key, "git-apply", &cfg, &review["ticket"]).is_err());
        assert_eq!(
            r.w.git(&["diff", "--cached", "--name-only"])
                .unwrap()
                .trim(),
            "notes"
        );
    }
    #[test]
    fn additive_role_checks_git_base_and_collisions() {
        let mut r = Repo::new("creator");
        let k = "studio/create";
        let ctx = r.w.context(&r.c).unwrap();
        let cfg = json!({"base":ctx["identity"],"creation":{"kind":"route","destination":"steps","workflow":"demo","trigger":"schedule","id":"daily","time":"13:20","steps":[{"kind":"new-agent"},{"kind":"format","template":"{{input}}!"}],"agent":{"id":"hello","model":"simple","name":"Assistant","instructions":"Welcome","tools":[]}}});
        assert!(
            r.call(
                "application/fixture",
                "git-open",
                &Value::Null,
                &Value::Null
            )
            .is_err()
        );
        let plan = r.call(k, "git-review", &cfg, &Value::Null).unwrap();
        let ticket = &plan["ticket"];
        assert_eq!(plan["diff"].as_array().unwrap().len(), 5);
        let collision = r.w.root.join("src/agent360_src/agents/hello.rs");
        fs::write(&collision, "preserve").unwrap();
        assert!(r.call(k, "git-apply", &cfg, ticket).is_err());
        assert_eq!(fs::read_to_string(&collision).unwrap(), "preserve");
        fs::remove_file(collision).unwrap();
        r.w.git(&["switch", "-c", "other"]).unwrap();
        assert!(r.call(k, "git-apply", &cfg, ticket).is_err());
        r.w.git(&["switch", "main"]).unwrap();
        let plan = r.call(k, "git-review", &cfg, &Value::Null).unwrap();
        r.call(k, "git-apply", &cfg, &plan["ticket"]).unwrap();
        let workflow =
            fs::read_to_string(r.w.root.join("src/agent360_src/workflows/demo.rs")).unwrap();
        assert!(workflow.contains("builtins::START") && workflow.contains("builtins::END"));
        assert!(
            read(&r.w.root, ENTRY)
                .unwrap()
                .unwrap()
                .contains("triggered_workflow(daily => demo);")
        );
    }
    #[test]
    fn author_rejects_stale_sources_and_incompatible_state() {
        let mut r = Repo::new("author");
        let key = "application/fixture";
        let x = r.call(key, "git-open", &Value::Null, &Value::Null).unwrap();
        let patch = json!({"base":x["base"],"edits":[{"id":x["files"][0]["id"],"next":"fn replacement() {}"}]});
        fs::write(r.w.root.join(ENTRY), "concurrent edit").unwrap();
        assert!(r.call(key, "git-save", &patch, &Value::Null).is_err());
        assert_eq!(read(&r.w.root, ENTRY).unwrap().unwrap(), "concurrent edit");
        let db = &r.w.db;
        db.execute("INSERT INTO recovery VALUES(1,'fixture','[]',0)", [])
            .unwrap();
        assert!(journal::open(&r.w.root.join("state.sqlite")).is_err());
        assert!(journal::clean(db).is_err());
        db.execute_batch("DELETE FROM recovery; PRAGMA user_version=999;")
            .unwrap();
        assert!(journal::open(&r.w.root.join("state.sqlite")).is_err());
    }
}
