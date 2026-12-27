use super::*;
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Version {
    #[serde(rename = "1")]
    V1,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Lifetime {
    Run,
    Thread,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Files {
    List,
    Read,
    ProposeWrite,
    Delete,
}
impl Files {
    pub fn permission(self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Read => "read",
            Self::ProposeWrite => "write",
            Self::Delete => "delete",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    ReadOnly,
    Review,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Backend {
    Memory,
    Local,
    Custom,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Filesystem {
    pub kind: Backend,
    pub binding: String,
    pub mode: Access,
    pub max_bytes: usize,
}
impl Filesystem {
    pub fn binding(name: &str) -> Self {
        Self {
            kind: Backend::Custom,
            binding: name.into(),
            mode: Access::ReadOnly,
            max_bytes: 1 << 20,
        }
    }
    pub fn review_writes(mut self) -> Self {
        self.mode = Access::Review;
        self
    }
    pub fn read_only(mut self) -> Self {
        self.mode = Access::ReadOnly;
        self
    }
    pub fn limit_bytes(mut self, n: usize) -> Self {
        self.max_bytes = n;
        self
    }
}
pub struct MemoryFilesystem;
impl MemoryFilesystem {
    pub fn per_run() -> Filesystem {
        Filesystem {
            kind: Backend::Memory,
            ..Filesystem::binding("memory").review_writes()
        }
    }
}
pub struct LocalFilesystem;
impl LocalFilesystem {
    pub fn binding(name: &str) -> Filesystem {
        Filesystem {
            kind: Backend::Local,
            ..Filesystem::binding(name)
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Mount {
    pub path: String,
    pub filesystem: Filesystem,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
pub struct Skills {
    pub roots: Vec<String>,
    pub names: Vec<String>,
}
impl Skills {
    pub fn from(root: &str) -> Self {
        Self {
            roots: vec![root.into()],
            names: vec![],
        }
    }
    pub fn allow(mut self, names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.names.extend(names.into_iter().map(Into::into));
        self
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    Keyword,
    Vector,
    Hybrid,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Search {
    pub mode: SearchMode,
    pub roots: Vec<String>,
}
impl Search {
    pub fn keyword() -> Self {
        Self {
            mode: SearchMode::Keyword,
            roots: vec![],
        }
    }
    pub fn under(mut self, path: &str) -> Self {
        self.roots.push(path.into());
        self
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReportLimits {
    pub input: usize,
    pub output: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<ReportLimits>,
    pub version: Version,
    pub mounts: Vec<Mount>,
    pub tools: Vec<Files>,
    pub ttl_ms: u64,
    pub lifetime: Lifetime,
    pub max_files: usize,
    pub max_bytes: usize,
    pub max_requests: usize,
    pub skills: Skills,
    pub search: Option<Search>,
}
impl Default for WorkspaceSpec {
    fn default() -> Self {
        Self {
            version: Version::V1,
            report: None,
            mounts: vec![],
            tools: vec![],
            ttl_ms: 900_000,
            lifetime: Lifetime::Run,
            max_files: 256,
            max_bytes: 4 << 20,
            max_requests: 4096,
            skills: Skills::default(),
            search: None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum View {
    #[default]
    ToolsOnly,
    Shared {
        root: String,
    },
    Staged {
        inputs: BTreeMap<String, String>,
        outputs: BTreeMap<String, String>,
    },
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Local,
    Docker,
    Custom,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SandboxSpec {
    pub version: Version,
    pub workspace: String,
    pub provider: Provider,
    pub binding: String,
    pub commands: Vec<String>,
    pub view: View,
    pub isolated: bool,
    pub timeout_ms: u64,
    pub max_output_bytes: usize,
    pub desktop: bool,
    pub lsp: Option<String>,
}
impl SandboxSpec {
    pub fn new(provider: Provider, binding: &str) -> Self {
        Self {
            version: Version::V1,
            workspace: String::new(),
            provider,
            binding: binding.into(),
            commands: vec![],
            view: View::ToolsOnly,
            isolated: provider != Provider::Local,
            timeout_ms: 1000,
            max_output_bytes: 65536,
            desktop: false,
            lsp: None,
        }
    }
    pub fn command(mut self, id: &str) -> Self {
        self.commands.push(id.into());
        self
    }
    pub fn revision(&self) -> Result<String> {
        hash(self)
    }
}
pub(super) fn name(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}
impl WorkspaceSpec {
    pub fn revision(&self) -> Result<String> {
        hash(self)
    }
}

#[derive(Default, Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Requested {
    pub files: Vec<Files>,
    pub skills: Vec<String>,
    pub search: Option<SearchMode>,
    pub mounts: Vec<String>,
    pub commands: Vec<String>,
    pub observe: bool,
    pub interact: bool,
    pub inspect: bool,
}
impl Requested {
    pub fn files(mut self, files: impl IntoIterator<Item = Files>) -> Self {
        self.files.extend(files);
        self
    }
    pub fn mount(mut self, root: &str) -> Self {
        self.mounts.push(root.into());
        self
    }
    pub fn skill(mut self, id: &str) -> Self {
        self.skills.push(id.into());
        self
    }
    pub fn search(mut self, mode: SearchMode) -> Self {
        self.search = Some(mode);
        self
    }
    pub fn command(mut self, id: &str) -> Self {
        self.commands.push(id.into());
        self
    }
    pub fn validate(&self, w: &WorkspaceSpec) -> Result<()> {
        if !unique(&self.files)
            || !unique(&self.skills)
            || !unique(&self.mounts)
            || !unique(&self.commands)
            || self.files.iter().any(|f| !w.tools.contains(f))
            || self
                .mounts
                .iter()
                .any(|r| !w.mounts.iter().any(|m| &m.path == r))
            || self.skills.iter().any(|k| !w.skills.names.contains(k))
            || self
                .search
                .is_some_and(|s| w.search.as_ref().is_none_or(|cfg| cfg.mode != s))
            || (self.search.is_some() || !self.skills.is_empty())
                && !self.files.contains(&Files::Read)
        {
            return Err(denied());
        }
        Ok(())
    }
}
fn unique<T: Ord>(items: &[T]) -> bool {
    items.iter().collect::<BTreeSet<_>>().len() == items.len()
}
pub(super) fn canonical(path: &str) -> Result<()> {
    if path == "/" {
        return Ok(());
    }
    let p = path.strip_prefix('/').ok_or_else(denied)?;
    if path.len() > 512 || p.split('/').count() > 64 {
        return Err(denied());
    }
    for s in p.split('/') {
        let base = s.split('.').next().unwrap_or("").to_ascii_lowercase();
        if s.is_empty()
            || s.len() > 255
            || s.ends_with('.')
            || !s
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            || matches!(base.as_str(), "con" | "prn" | "aux" | "nul")
            || base.len() == 4
                && (base.starts_with("com") || base.starts_with("lpt"))
                && base.as_bytes()[3].is_ascii_digit()
        {
            return Err(denied());
        }
    }
    Ok(())
}
pub(super) fn under(p: &str, root: &str) -> bool {
    root == "/" || p == root || p.strip_prefix(root).is_some_and(|s| s.starts_with('/'))
}
impl WorkspaceSpec {
    pub fn validate(&self) -> Result<()> {
        if self
            .report
            .as_ref()
            .is_some_and(|r| !(1..=65536).contains(&r.input) || !(1..=65536).contains(&r.output))
            || !(1..=32).contains(&self.mounts.len())
            || !(1..=86_400_000).contains(&self.ttl_ms)
            || !(1..=4096).contains(&self.max_files)
            || !(1..=64 << 20).contains(&self.max_bytes)
            || !(1..=65536).contains(&self.max_requests)
            || !unique(&self.tools)
            || !unique(&self.skills.names)
            || self.skills.names.iter().any(|s| !name(s))
        {
            return Err(denied());
        }
        for (i, m) in self.mounts.iter().enumerate() {
            canonical(&m.path)?;
            let fs = &m.filesystem;
            if !name(&fs.binding)
                || fs.kind == Backend::Local && fs.mode != Access::ReadOnly
                || !(1..=64 << 20).contains(&fs.max_bytes)
                || self.lifetime == Lifetime::Thread && fs.kind == Backend::Memory
            {
                return Err(denied());
            }
            for n in &self.mounts[..i] {
                let (a, b) = (m.path.to_ascii_lowercase(), n.path.to_ascii_lowercase());
                if under(&a, &b)
                    || under(&b, &a)
                    || fs.kind != Backend::Memory && fs.binding == n.filesystem.binding
                {
                    return Err(denied());
                }
            }
        }
        if self.search.as_ref().is_some_and(|s| s.roots.is_empty())
            || self.skills.roots.is_empty() != self.skills.names.is_empty()
        {
            return Err(denied());
        }
        for root in self
            .skills
            .roots
            .iter()
            .chain(self.search.iter().flat_map(|s| &s.roots))
        {
            canonical(root)?;
            if !self.tools.contains(&Files::Read)
                || !self.mounts.iter().any(|m| under(root, &m.path))
            {
                return Err(denied());
            }
        }
        Ok(())
    }
}
impl SandboxSpec {
    pub fn validate(&self, ws: &WorkspaceSpec) -> Result<()> {
        ws.validate()?;
        if !name(&self.binding)
            || !name(&self.workspace)
            || !unique(&self.commands)
            || self.commands.iter().any(|k| !name(k))
            || self.commands.is_empty() && !self.desktop && self.lsp.is_none()
            || self.lsp.as_ref().is_some_and(|n| !name(n))
            || !(1..=ws.ttl_ms.min(60000)).contains(&self.timeout_ms)
            || !(1..=4 << 20).contains(&self.max_output_bytes)
        {
            return Err(denied());
        }
        if self.provider == Provider::Local
            && (self.isolated
                || self.desktop
                || self.lsp.is_some()
                || matches!(self.view, View::Shared { .. }))
        {
            return Err(Error("isolation_required".into()));
        }
        let available =
            |p: &str| canonical(p).is_ok() && ws.mounts.iter().any(|m| under(p, &m.path));
        match &self.view {
            View::Shared { root } if !available(root) => return Err(denied()),
            View::Staged { inputs, outputs } => {
                if inputs.len() + outputs.len() > ws.max_files {
                    return Err(denied());
                }
                let mut paths = BTreeSet::new();
                for (rel, src) in inputs.iter().chain(outputs) {
                    canonical(&format!("/{rel}"))?;
                    if rel.is_empty() || !paths.insert(rel.to_ascii_lowercase()) || !available(src)
                    {
                        return Err(denied());
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}
