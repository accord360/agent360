//! Legacy development previews use the same private, scoped writer and
//! single-use review path as linked projects. No filesystem access in Axum.
use super::*;
impl Session {
    pub(super) fn development(&self, rights: &Value) -> bool {
        self.host.cfg.sync_writer.is_some()
            && self.host.local()
            && rights["edit"] == true
            && rights["full_catalog"] == true
            && rights["linked"] != true
            && rights["managed"] != true
            && self.token.len() >= 24
            && var("AGENT360_DEVELOPER_TOKEN").as_ref() == Some(&self.token)
    }
    pub(super) async fn sync(
        &self,
        sid: &str,
        action: &str,
        i: &Input,
        app: &Value,
    ) -> Result<Value> {
        let socket = self.host.cfg.sync_writer.as_ref().ok_or(DENIED)?;
        let key = i.key.as_deref().ok_or(INVALID)?;
        let (kind, id) = key.split_once('/').ok_or(INVALID)?;
        let base = i.base.ok_or(INVALID)?;
        let path = format!("components/{}/{}", segment(kind)?, segment(id)?);
        let detail = self.get(&path).await?;
        if detail["generation"] != base || app["generation"] != base {
            return Err(STALE);
        }
        let direct = action.starts_with("source-");
        let prompt = kind == "prompt";
        let owner = if direct || prompt {
            key
        } else {
            require(matches!(
                kind,
                "agent" | "model" | "binding" | "agent-tool" | "surface-option" | "step-schema"
            ))?;
            "configuration/defaults"
        };
        let actor = json!({"actor":self.actor,"session":sid,"tenant":"local","project":app["workspace"]["project"],"application":app["application"],"environment":"development","author":true,"sources":app["sources"],"generation":base});
        let opened = connector::exchange(
            socket,
            json!({"caller":actor,"request":{"action":"git-open","key":owner}}),
        )
        .await?;
        let files = opened["files"].as_array().ok_or(DENIED)?;
        let root = opened["context"]["directory"].as_str().ok_or(DENIED)?;
        let prefix = if root == "." {
            String::new()
        } else {
            format!("{root}/")
        };
        let mut candidates = vec![];
        for file in files {
            let name = file["path"]
                .as_str()
                .and_then(|s| s.strip_prefix(&prefix))
                .ok_or(DENIED)?;
            if !direct || name.ends_with(".rs") || name.ends_with(".md") {
                candidates.push((file, name));
            }
        }
        if action == "source-files" {
            return Ok(
                json!({"files":candidates.iter().map(|(f,p)|json!({"path":p,"content":f["text"]})).collect::<Vec<_>>()}),
            );
        }
        let (file, name) = candidates
            .into_iter()
            .find(|(_, p)| !direct || i.config["path"] == *p)
            .ok_or(DENIED)?;
        let text = file["text"].as_str().ok_or(DENIED)?;
        let mut preview = json!({"file":name,"before":text});
        let next = if direct {
            if i.config["original"] != text {
                return Err(STALE);
            }
            let next = i.config["next"].as_str().ok_or(INVALID)?;
            preview["after"] = json!(next);
            next.to_owned()
        } else {
            let mut data = detail["component"]["config"].clone();
            let revision = i.config["revision"].as_u64();
            if let Some(draft) = &i.id {
                require(revision.is_none())?;
                let proposal = self
                    .call(
                        &format!("drafts/{}/preview", segment(draft)?),
                        Some(json!({})),
                        None,
                    )
                    .await?;
                require(proposal["key"] == key && proposal["base"] == base)?;
                data = proposal["after"].clone();
            } else if let Some(revision) = revision {
                let history = self.get(&format!("{path}/versions")).await?;
                let version = history["versions"]
                    .as_array()
                    .ok_or(STALE)?
                    .iter()
                    .find(|v| {
                        v["revision"] == revision
                            && v["descriptor"]["kind"] == kind
                            && v["descriptor"]["id"] == id
                    })
                    .ok_or(STALE)?;
                data = version["descriptor"]["config"].clone();
            }
            let baseline = detail
                .get("source_default")
                .filter(|d| !d.is_null())
                .unwrap_or(&detail["default"]);
            let pretty = |v: &Value| serde_json::to_string_pretty(v).map_err(|_| INVALID);
            let fields: Vec<_> = data
                .as_object()
                .ok_or(INVALID)?
                .keys()
                .filter(|k| {
                    detail["component"]["config"].get(*k).is_some() && (!prompt || *k == "text")
                })
                .map(|k| json!(k))
                .collect();
            let picked = i.config["fields"].as_array().unwrap_or(&fields);
            require(!picked.is_empty() && picked.iter().all(|v| fields.contains(v)))?;
            preview["baseline"] = json!(pretty(baseline)?);
            preview["fields"] = json!(fields);
            if prompt {
                let next = format!("{}\n", data["text"].as_str().ok_or(INVALID)?.trim_end());
                require(
                    text.trim_end() == detail["default"]["text"].as_str().ok_or(STALE)?.trim_end()
                        || text == next,
                )?;
                preview["after"] = json!(next);
                next
            } else {
                let mut all: Value = serde_json::from_str(text).map_err(|_| INVALID)?;
                require(
                    all.is_object()
                        && (all.get(key).is_some() || detail["source_default"].is_null()),
                )?;
                let before = all.get(key).unwrap_or(&detail["default"]);
                require(before.is_object() && baseline.is_object())?;
                let mut merged = before.clone();
                for selected in picked {
                    let name = selected.as_str().ok_or(INVALID)?;
                    if before[name] != baseline[name] && before[name] != data[name] {
                        return Err(STALE);
                    }
                    merged[name] = data[name].clone();
                }
                preview["before"] = json!(pretty(before)?);
                preview["after"] = json!(pretty(&merged)?);
                all[key] = merged;
                pretty(&all)? + "\n"
            }
        };
        let review = matches!(action, "source-review" | "sync-preview");
        let request = json!({"action":if review{"compare"}else{"commit-comparison"},"key":owner,"ticket":i.ticket,"config":{"base":opened["base"],"component":key,"selection":i.config,"draft":i.id,"edits":[{"id":file["id"],"next":next}]}});
        require(self.active())?;
        let result = connector::exchange(socket, json!({"caller":actor,"request":request})).await?;
        if review {
            preview["ticket"] = result["ticket"].clone();
            Ok(preview)
        } else {
            Ok(result)
        }
    }
}
