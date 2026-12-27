use super::*;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillInfo {
    pub name: String,
    pub folder: String,
    pub revision: String,
}
pub struct SkillContent {
    pub instructions: String,
    pub assets: Manifest,
}
impl Lease {
    fn read_skill(&self, s: &Scope, folder: &str) -> Result<(SkillInfo, SkillContent)> {
        self.check(s, "skill")?;
        let (base, id) = folder.rsplit_once('/').ok_or_else(denied)?;
        if !self
            .spec
            .skills
            .roots
            .iter()
            .any(|root| root.trim_end_matches('/') == base)
            || !self.request.skills.iter().any(|x| x == id)
        {
            return Err(denied());
        }
        let raw = self.read(s, &format!("{folder}/SKILL.md"))?.data;
        if raw.len() > 32768 {
            return Err(denied());
        }
        let (header, body) = std::str::from_utf8(&raw)
            .ok()
            .and_then(|t| t.strip_prefix("---\n")?.split_once("\n---\n"))
            .ok_or_else(denied)?;
        if header.len() > 1024 || body.trim().is_empty() {
            return Err(denied());
        }
        let mut fields = BTreeMap::new();
        for field in header.lines() {
            let (k, v) = field.split_once(": ").ok_or_else(denied)?;
            if !matches!(k, "name" | "description" | "resources")
                || v.is_empty()
                || fields.insert(k, v).is_some()
            {
                return Err(denied());
            }
        }
        if fields.get("name") != Some(&id) {
            return Err(denied());
        }
        let mut assets = Manifest::new();
        let mut size = raw.len();
        if let Some(entries) = fields.get("resources") {
            for rel in entries.split(',').map(str::trim) {
                if assets.len() >= 16
                    || assets.contains_key(rel)
                    || !matches!(rel.rsplit_once('.'), Some((_, "md" | "txt" | "json")))
                {
                    return Err(denied());
                }
                let file = self.read(s, &format!("{folder}/{rel}"))?;
                size += file.data.len();
                if size > 131072 {
                    return Err(denied());
                }
                assets.insert(rel.to_owned(), file.data);
            }
        }
        self.check(s, "skill")?;
        Ok((
            SkillInfo {
                name: id.into(),
                folder: folder.into(),
                revision: hash(&(&self.pin, folder, &raw, &assets))?,
            },
            SkillContent {
                instructions: body.into(),
                assets,
            },
        ))
    }
    pub fn discover_skills(&self, s: &Scope) -> Result<Vec<SkillInfo>> {
        self.check(s, "skill")?;
        let mut found = vec![];
        for root in &self.spec.skills.roots {
            for n in self.list(s, root)? {
                if self.request.skills.contains(&n) {
                    if found.len() >= 64 {
                        return Err(denied());
                    }
                    found.push(
                        self.read_skill(s, &format!("{}/{n}", root.trim_end_matches('/')))?
                            .0,
                    );
                }
            }
        }
        Ok(found)
    }
    pub fn resolve_skill(&self, s: &Scope, selector: &str, local: &[&str]) -> Result<SkillInfo> {
        let mut matches = self
            .discover_skills(s)?
            .into_iter()
            .filter(|k| k.name == selector || k.folder == selector);
        let k = matches.next().ok_or_else(denied)?;
        if matches.next().is_some() || local.contains(&selector) {
            return Err(Error("ambiguous_skill".into()));
        }
        Ok(k)
    }
    pub fn activate_skill(&self, s: &Scope, info: &SkillInfo, g: &Grant) -> Result<SkillContent> {
        g.check(&info.revision, "activate")?;
        let (now, content) = self.read_skill(s, &info.folder)?;
        if now != *info {
            return Err(Error("stale_revision".into()));
        }
        g.check(&info.revision, "activate")?;
        Ok(content)
    }
}
