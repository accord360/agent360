//! One project-relative edit plan for local comparison and remote submission.
use super::*;
use crate::{ProjectSources, SourceWriter, workspace::digest};
use std::sync::LazyLock;

#[derive(Serialize)]
pub(super) struct Plan {
    pub owners: BTreeSet<String>,
    pub affected: BTreeSet<String>,
    pub impacts: BTreeSet<&'static str>,
    pub files: Vec<Change>,
}
#[derive(Serialize)]
pub(super) struct Change {
    pub path: String,
    pub before: String,
    pub after: String,
}
pub(super) fn safe(s: &str) -> Reply<()> {
    static BLOCK: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?i)[\x00-\x08\x0b\x0c\x0e-\x1f\x{fffd}]|-----BEGIN .*PRIVATE KEY|(?:secret|password|passwd|credential|api[_-]?key|token|cookie|authorization|conversation_history|runtime_payload|run_payload|messages|transcript)["']?\s*(?::\s*&?str\s*)?[:=]\s*\S|bearer\s+[a-z0-9._-]{8,}|[a-z][\w+.-]*://[^\s/]*@|sk-[\w-]{16,}|AIza[\w-]{30,}|xox[baprs]-[\w-]+|gh[pousr]_\w{20,}|github_pat_\w+|AKIA[A-Z0-9]{16}"#).unwrap()
    });
    if s.len() > FILE_LIMIT || BLOCK.is_match(s) || s.replace("\r\n", "").contains('\r') {
        return Err(Failure::Denied);
    }
    Ok(())
}
pub(super) fn fields(schema: &Value, data: &Value) -> Reply<()> {
    let rules = schema["properties"]
        .as_object()
        .ok_or(Failure::Unsupported)?;
    let obj = data.as_object().ok_or(Failure::Invalid)?;
    check(obj.len() == rules.len())?;
    for (key, r) in rules {
        let value = obj.get(key).ok_or(Failure::Invalid)?;
        check(match r["type"].as_str() {
            Some("integer") => value.as_i64().is_some_and(|n| {
                n >= r["minimum"].as_i64().unwrap_or(i64::MIN)
                    && n <= r["maximum"].as_i64().unwrap_or(i64::MAX)
            }),
            Some("string") => value.as_str().is_some_and(|s| {
                !s.trim().is_empty()
                    && s.len() <= r["maxLength"].as_u64().unwrap_or(32768) as usize
                    && r["enum"].as_array().is_none_or(|a| a.contains(value))
            }),
            Some("boolean") => value.is_boolean(),
            Some("json-schema") => value.is_object() || value.is_null(),
            _ => false,
        })?;
    }
    Ok(())
}
fn affected(map: &ProjectSources, owners: &BTreeSet<String>) -> BTreeSet<String> {
    let mut out = owners.clone();
    loop {
        let count = out.len();
        for (k, links) in map
            .references
            .iter()
            .chain(map.resources.iter().map(|(k, r)| (k, &r.references)))
        {
            if links.iter().any(|key| out.contains(key)) {
                out.insert(k.clone());
            }
        }
        if count == out.len() {
            return out;
        }
    }
}
impl SourceHost {
    pub(super) fn edit(
        &self,
        v: &SourceView,
        p: &ReviewPolicy,
        file: &str,
        next: Option<&str>,
        c: &ExecutionControl,
    ) -> Reply<Plan> {
        let b = &v.binding;
        let a = self.access(&b.identity.instance, c)?;
        let root = &b.identity.project;
        let base = &b.revision.commit;
        let tree = a.tree(&p.scope.repository, base, c)?;
        check(crate::valid_source_path(file) && v.files.iter().any(|f| f == file))?;
        let read = |f: &str| {
            String::from_utf8(tree.read(&path(root, f), c)?).map_err(|_| Failure::Invalid)
        };
        let raw = read("studio.bindings.json")?;
        check(Some(digest(&raw)) == b.index_digest)?;
        let map: ProjectSources = serde_json::from_str(&raw).map_err(|_| Failure::Invalid)?;
        let mut owners = BTreeSet::new();
        let mut impacts = BTreeSet::new();
        let mut protected = false;
        let mut writer = None;
        let mut schema = None;
        for (key, paths) in &map.components {
            if !paths.iter().any(|s| s == file) {
                continue;
            }
            check(paths.len() == 1 && !map.system.contains_key(key))?;
            owners.insert(key.clone());
            let resource = map.resources.get(key);
            let kind = key.split('/').next().ok_or(Failure::Invalid)?;
            let w = resource
                .and_then(|r| r.writer.clone())
                .or_else(|| map.writers.get(key).cloned());
            match kind {
                "table" => {
                    impacts.insert("Schema and constraint changes require migration review");
                    protected = true;
                }
                "workspace" | "sandbox" => {
                    impacts.insert("Resource limits require security and adapter review");
                    protected = true;
                }
                "application" => {
                    impacts.insert("Project registration and generated metadata");
                    protected = true;
                }
                _ => (),
            }
            if let Some(r) = resource {
                if !r.schema.is_null() {
                    schema = Some(&r.schema);
                }
                if r.read_only.is_some() || r.writer.is_none() {
                    if !matches!(kind, "workspace" | "sandbox") {
                        return Err(Failure::Unsupported);
                    }
                    continue;
                }
            }
            let w = w.ok_or(Failure::Unsupported)?;
            check(writer.as_ref().is_none_or(|previous| previous == &w))?;
            writer = Some(w);
        }
        check(!owners.is_empty())?;
        let mut affected = affected(&map, &owners);
        if !affected.is_subset(&p.owners) {
            return Err(Failure::Denied);
        }
        let before = read(file)?;
        safe(&before)?;
        let after = next.unwrap_or(&before);
        safe(after)?;
        if next.is_some() {
            check(!after.trim().is_empty() && after != before)?;
            match writer {
                Some(SourceWriter::Rust) => check(file.ends_with(".rs"))?,
                Some(SourceWriter::Markdown) => {
                    check(file.ends_with(".md") && owners.iter().all(|s| s.starts_with("prompt/")))?
                }
                Some(SourceWriter::Json | SourceWriter::Settings) => {
                    check(file.ends_with(".json"))?;
                    let value: Value = serde_json::from_str(after).map_err(|_| Failure::Invalid)?;
                    let schema = schema.ok_or(Failure::Unsupported)?;
                    if writer == Some(SourceWriter::Settings) {
                        let old: Value =
                            serde_json::from_str(&before).map_err(|_| Failure::Invalid)?;
                        let old = old.as_object().ok_or(Failure::Invalid)?;
                        let new = value.as_object().ok_or(Failure::Invalid)?;
                        check(old.keys().eq(new.keys()))?;
                        for (k, val) in new {
                            if old.get(k) != Some(val) {
                                check(p.owners.contains(k))?;
                                fields(&schema["properties"][k]["schema"], val)?;
                                affected.insert(k.clone());
                            }
                        }
                    } else {
                        fields(schema, &value)?;
                    }
                }
                None if protected => check(file.ends_with(".rs"))?,
                _ => return Err(Failure::Unsupported),
            }
        }
        let mut files = vec![Change {
            path: file.into(),
            before: before.clone(),
            after: after.into(),
        }];
        if next.is_some() && protected {
            let receipt = p
                .checks
                .iter()
                .find(|r| r.base == *base && r.path == file && r.after_digest == digest(after))
                .ok_or(Failure::Unsupported)?;
            let generated: ProjectSources =
                serde_json::from_str(&receipt.index).map_err(|_| Failure::Invalid)?;
            check(
                generated.version == map.version
                    && generated.project == map.project
                    && !receipt.affected.is_empty(),
            )?;
            affected.extend(receipt.affected.iter().cloned());
            let old: Value = serde_json::from_str(&raw).map_err(|_| Failure::Invalid)?;
            let new: Value = serde_json::from_str(&receipt.index).map_err(|_| Failure::Invalid)?;
            for section in ["components", "resources", "references", "writers", "system"] {
                for k in [&new, &old]
                    .into_iter()
                    .filter_map(|v| v[section].as_object())
                    .flat_map(|v| v.keys())
                {
                    if new[section][k] != old[section][k] {
                        affected.insert(k.clone());
                    }
                }
            }
            if !affected.is_subset(&p.owners) {
                return Err(Failure::Denied);
            }
            if receipt.index != raw {
                let grant = self.policy[&b.identity.instance]
                    .iter()
                    .find(|a| a.project == *root && a.repository == b.identity.repository)
                    .ok_or(Failure::Denied)?;
                if !grant.paths.is_empty()
                    && !grant.paths.iter().any(|x| x == "studio.bindings.json")
                {
                    return Err(Failure::Denied);
                }
                safe(&raw)?;
                safe(&receipt.index)?;
                files.push(Change {
                    path: "studio.bindings.json".into(),
                    before: raw,
                    after: receipt.index.clone(),
                });
            }
        }
        let plan = Plan {
            files,
            owners,
            affected,
            impacts,
        };
        if serde_json::to_vec(&plan)
            .map_err(|_| Failure::Invalid)?
            .len()
            > 950_000
        {
            return Err(Failure::Limit);
        }
        Ok(plan)
    }
}

pub(super) struct Additions {
    pub modules: BTreeMap<String, String>,
    pub imports: Vec<String>,
    pub declarations: Vec<String>,
}
impl Additions {
    // The writer can add new Rust modules, never replace existing module
    // bodies or change existing routes. Only accept SDK inventory syntax.
    pub(super) fn insert(&self, before: &str) -> Reply<String> {
        let re = |pattern| regex::Regex::new(pattern).map_err(|_| Failure::Invalid);
        let first = re(r"(?m)^use super::[^;]+;[ \t]*\r?$")?
            .find(before)
            .ok_or(Failure::Unsupported)?;
        let declaration = re(
            r#"(?m)^([ \t]*)[^\n]*\bagent360_sdk::project!\s*\{\s*(?:"[^"\n]+"|\w+);[ \t]*\r?$"#,
        )?;
        let mut locations = declaration.captures_iter(before);
        let start = locations.next().ok_or(Failure::Unsupported)?;
        check(locations.next().is_none() && first.end() < start.get(0).unwrap().start())?;
        let import = re(
            r"^use super::(agents|workflows|triggers)::([a-z][a-z_0-9]{0,62})::([a-z][a-z_0-9]{0,62});$",
        )?;
        let route = re(r"^triggered_workflow\(([a-z][a-z_0-9]*) => ([a-z][a-z_0-9]*)\);$")?;
        let mut expected = BTreeSet::new();
        let mut files = BTreeSet::new();
        for line in &self.imports {
            let m = import.captures(line).ok_or(Failure::Invalid)?;
            let name = &m[2];
            check(name == &m[3])?;
            let kind = m[1].trim_end_matches('s');
            check(expected.insert(format!("{kind}({name});")))?;
            files.insert(format!("src/agent360_src/{kind}s/{name}.rs"));
            if kind == "agent" {
                files.insert(format!("src/agent360_src/agents/prompts/{name}.md"));
            }
        }
        check(
            files == self.modules.keys().cloned().collect()
                && !files.is_empty()
                && files.len() <= 4,
        )?;
        let eol = if before.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let mut additions = String::new();
        for line in &self.declarations {
            if let Some(m) = route.captures(line) {
                check(self.declarations.contains(&format!("trigger({});", &m[1])))?;
                let target = format!("workflow({});", &m[2]);
                check(self.declarations.contains(&target) || before.contains(&target))?;
            } else if matches!(
                line.as_str(),
                "step(agent360_sdk::builtins::START);"
                    | "step(agent360_sdk::builtins::END);"
                    | "step(agent360_sdk::builtins::CALL_AGENT);"
                    | "step(agent360_sdk::builtins::REPLY);"
            ) {
                if before.contains(line) || before.contains(&line.replace("agent360_sdk::", "")) {
                    continue;
                }
            } else {
                check(expected.remove(line) && !before.contains(line))?;
            }
            additions.push_str(eol);
            additions.push_str(&start[1]);
            additions.push_str("    ");
            additions.push_str(line);
        }
        check(expected.is_empty())?;
        let mut result = before.to_owned();
        let header = start.get(0).unwrap();
        result.insert_str(
            header.start() + header.as_str().trim_end().len(),
            &additions,
        );
        result.insert_str(
            first.start() + first.as_str().trim_end().len(),
            &format!("{eol}{}", self.imports.join(eol)),
        );
        Ok(result)
    }
}
impl SourceHost {
    pub(super) fn creation(
        &self,
        v: &SourceView,
        p: &ReviewPolicy,
        change: Additions,
        c: &ExecutionControl,
    ) -> Reply<Plan> {
        const ENTRY: &str = "src/agent360_src/project.rs";
        let b = &v.binding;
        let root = &b.identity.project;
        // Explicit full-project, additive code-author grant. No existing
        // prompt, per-file, or discovery grant confers this authority.
        if !p.owners.contains("studio/create")
            || !self.policy[&b.identity.instance].iter().any(|a| {
                a.project == *root && a.repository == b.identity.repository && a.paths.is_empty()
            })
        {
            return Err(Failure::Denied);
        }
        let access = self.access(&b.identity.instance, c)?;
        let tree = access.tree(&p.scope.repository, &b.revision.commit, c)?;
        let read = |file: &str| {
            String::from_utf8(tree.read(&path(root, file), c)?).map_err(|_| Failure::Invalid)
        };
        let raw = read("studio.bindings.json")?;
        let before = read(ENTRY)?;
        check(Some(digest(&raw)) == b.index_digest && Some(digest(&before)) == b.entry_digest)?;
        let map: ProjectSources = serde_json::from_str(&raw).map_err(|_| Failure::Invalid)?;
        let mut affected: BTreeSet<_> = map.components.keys().cloned().collect();
        affected.insert("studio/create".into());
        if !affected.is_subset(&p.owners) {
            return Err(Failure::Denied);
        }
        safe(&before)?;
        let after = change.insert(&before)?;
        safe(&after)?;
        let mut files = vec![Change {
            path: ENTRY.into(),
            before,
            after,
        }];
        for (file, content) in change.modules {
            let full = path(root, &file);
            check(
                crate::valid_source_path(&file) && safe_path(&full) && !content.trim().is_empty(),
            )?;
            check(!tree.paths().any(|f| f.eq_ignore_ascii_case(&full)))?;
            safe(&content)?;
            files.push(Change {
                path: file,
                before: String::new(),
                after: content,
            });
        }
        let plan=Plan{owners:[format!("application/{}",root.application),"studio/create".into()].into(),affected,
            impacts:["Review new Rust code and regenerate and verify studio.bindings.json in a trusted checkout before merging."].into(),files};
        if serde_json::to_vec(&plan)
            .map_err(|_| Failure::Invalid)?
            .len()
            > 950_000
        {
            return Err(Failure::Limit);
        }
        Ok(plan)
    }
}
