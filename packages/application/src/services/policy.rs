use super::*;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Mode {
    User,
    System { principal: String },
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Parent,
    Root,
    Slot(String),
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub path: Vec<String>,
    pub target: String,
    pub choice: Choice,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub mode: Mode,
    pub roots: Map<String, String>,
    pub selections: Vec<Selection>,
    /// Exact need digest to reviewed slot. A user exception never inherits.
    pub shared: Map<String, String>,
}
impl Policy {
    pub fn user() -> Self {
        Self {
            mode: Mode::User,
            roots: Map::new(),
            selections: vec![],
            shared: Map::new(),
        }
    }
    pub fn system(id: &str) -> Self {
        Self {
            mode: Mode::System {
                principal: id.into(),
            },
            ..Self::user()
        }
    }
    pub fn root(mut self, service: &str, slot: &str) -> Self {
        self.roots.insert(service.into(), slot.into());
        self
    }
    pub fn select(mut self, path: &[&str], target: &str, choice: Choice) -> Self {
        self.selections.push(Selection {
            path: path.iter().map(|s| s.to_string()).collect(),
            target: target.into(),
            choice,
        });
        self
    }
    pub fn share(mut self, n: &Need, slot: &str) -> Result<Self> {
        check(name(slot) && self.shared.insert(n.id()?, slot.into()).is_none())?;
        Ok(self)
    }
    pub fn assignments(&self, m: &Manifest) -> Result<Vec<Assignment>> {
        let mut seen = Set::new();
        match &self.mode {
            Mode::User => {
                check(self.roots.is_empty() && self.selections.is_empty())?;
                for (id, slot) in &self.shared {
                    check(name(slot) && m.needs.iter().any(|n| n.id().is_ok_and(|v| &v == id)))?
                }
            }
            Mode::System { principal } => {
                check(name(principal) && self.shared.is_empty())?;
                for (target, slot) in &self.roots {
                    check(name(slot) && m.needs.iter().any(|n| &n.target.key() == target))?
                }
                for s in &self.selections {
                    check(
                        !s.path.is_empty()
                            && seen.insert((&s.path, &s.target))
                            && m.needs
                                .iter()
                                .any(|n| s.target == n.target.key() && n.path.starts_with(&s.path)),
                    )?;
                }
            }
        }
        let mut out = vec![];
        for n in &m.needs {
            let id = n.id()?;
            let key = n.target.key();
            let (source, slot) = match self.mode {
                Mode::User => match self.shared.get(&id) {
                    None => (Provenance::Personal, None),
                    Some(s) => (Provenance::Shared, Some(s.clone())),
                },
                Mode::System { .. } => {
                    let root = self.roots.get(&key).ok_or_else(|| {
                        Error(format!("required system selection missing for {key}"))
                    })?;
                    let mut result = (Provenance::Inherited, Some(root.clone()));
                    for i in 1..=n.path.len() {
                        if let Some(s) = self
                            .selections
                            .iter()
                            .find(|s| s.path == n.path[..i] && s.target == key)
                        {
                            match &s.choice {
                                Choice::Parent => {}
                                Choice::Root => result = (Provenance::Root, Some(root.clone())),
                                Choice::Slot(slot) => {
                                    check(name(slot))?;
                                    result = (Provenance::Override, Some(slot.clone()))
                                }
                            }
                        }
                        if i < n.path.len() {
                            result.0 = Provenance::Inherited;
                        }
                    }
                    result
                }
            };
            out.push(Assignment {
                need: n.clone(),
                source,
                slot,
            });
        }
        Ok(out)
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    Personal,
    Shared,
    Root,
    Inherited,
    Override,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Assignment {
    pub need: Need,
    pub source: Provenance,
    pub slot: Option<String>,
}
/// Context for the trusted endpoint. References are resolved only inside the
/// configured adapter. Forward neither the server login nor user grants.
pub struct Lease<'a> {
    pub need: &'a Need,
    pub source: Provenance,
    pub credential_ref: &'a str,
    pub method: &'a str,
    pub version: u64,
}
pub struct Request<'a> {
    pub subject: &'a str,
    pub mode: &'a Mode,
    pub operation: &'a str,
    pub service: &'a str,
    pub input: &'a Value,
    pub idempotency_key: &'a str,
    pub leases: &'a [Lease<'a>],
}
/// Deployment policy and authenticated MCP transport. Default behavior denies.
pub trait Driver: Send + Sync {
    /// Validate the live adapter's schema, audience and ability to constrain resources.
    fn supports(&self, definition: &Definition, need: &Need, method: &str) -> bool;
    fn permits(&self, subject: &str, mode: &Mode, need: &Need) -> bool;
    fn assignment_allowed(
        &self,
        route: &str,
        slot: &str,
        connection: &str,
        assignment: &Assignment,
    ) -> bool;
    fn execute(&self, request: Request<'_>) -> Result<Value>;
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Pin {
    pub route: String,
    pub subject: String,
    pub mode: Mode,
    pub revision: String,
    pub assignments: Vec<Assignment>,
    pub selected: Map<String, String>,
    pub origin: Option<(String, String)>,
}
#[derive(Clone, Default)]
pub struct Deployment {
    pub connect: Option<Arc<dyn ConnectAdapter>>,
    pub driver: Option<Arc<dyn Driver>>,
    pub slots: Map<(String, String), String>,
}
impl Deployment {
    pub fn bind(&mut self, route: &str, slot: &str, id: &str) -> Result<()> {
        check(name(slot) && name(id))?;
        let key = (route.into(), slot.into());
        check(!self.slots.contains_key(&key))?;
        self.slots.insert(key, id.into());
        Ok(())
    }
}
