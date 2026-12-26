//! Reachable, versioned operation requirements. A path is a sequence of actual
//! placements, never an account supplied by an event or a model.
use super::*;
use crate::inventory::Inventory;
use agent360_core::composition::UseRole;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Access {
    pub owner: String,
    pub placement: String,
    pub service: String,
    pub operation: String,
    #[serde(default)]
    pub files: Set<String>,
    pub resource: String,
    pub skill: Option<(String, String)>,
    pub conditional: bool,
}
impl Access {
    pub fn new(
        owner: &str,
        placement: &str,
        service: &str,
        operation: &str,
        resource: &str,
    ) -> Self {
        Self {
            files: Set::new(),
            owner: owner.into(),
            placement: placement.into(),
            service: service.into(),
            operation: operation.into(),
            resource: resource.into(),
            skill: None,
            conditional: false,
        }
    }
    pub fn file(mut self, name: &str) -> Self {
        self.files.insert(name.into());
        self
    }
    pub fn conditional(mut self) -> Self {
        self.conditional = true;
        self
    }
    pub fn skill(mut self, id: &str, pin: &str) -> Self {
        self.skill = Some((id.into(), pin.into()));
        self
    }
    pub fn capability(&self) -> String {
        format!("{}:{}", self.service, self.operation)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Need {
    pub binding_revision: String,
    pub path: Vec<String>,
    pub source: String,
    pub target: Target,
    pub audience: String,
    pub operation: String,
    pub resource: String,
    pub scopes: Scopes,
    pub reasons: Vec<String>,
    pub conditional: bool,
}
impl Need {
    pub fn id(&self) -> Result<String> {
        git::digest(self)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Manifest {
    pub workflow: String,
    pub revision: String,
    pub needs: Vec<Need>,
}
impl Manifest {
    pub fn diff(&self, next: &Self) -> Value {
        json!({"added":next.needs.iter().filter(|n|!self.needs.contains(n)).collect::<Vec<_>>(),
 "removed":self.needs.iter().filter(|n|!next.needs.contains(n)).collect::<Vec<_>>()})
    }
    pub fn inspect(&self, access: DiscoveryScope<'_>) -> Value {
        let visible = |key: &str| match access {
            DiscoveryScope::All => true,
            DiscoveryScope::Only(keys) => keys.contains(key),
        };
        let mut rows = vec![];
        for n in &self.needs {
            if !visible(&n.target.key()) {
                continue;
            }
            if n.reasons.iter().all(|r| visible(r)) {
                rows.push(json!(n));
            } else {
                let redacted = json!({"target":n.target.key(),"restricted":true,"reason":"Contact an authorized project owner"});
                if !rows.contains(&redacted) {
                    rows.push(redacted)
                }
            }
        }
        json!(rows)
    }
}
pub type SkillReader = Arc<dyn Fn(&str, &str, Option<&str>) -> Result<String> + Send + Sync>;
pub type LocalAdapter = Arc<dyn Fn(&str, Value, &str, &str) -> Result<Value> + Send + Sync>;
#[derive(Clone, Default)]
pub struct Plan {
    pub skills: Map<String, SkillReader>,
    pub local: Map<String, LocalAdapter>,
    pub services: Services,
    pub access: Vec<Access>,
    pub routes: Map<(String, Option<String>), Policy>,
    pub deployment: Deployment,
}
impl Plan {
    pub fn provide_skill(&mut self, id: &str, reader: SkillReader) {
        self.skills.insert(id.into(), reader);
    }
    pub fn compile(&self, inventory: &Inventory, workflow: &str) -> Result<Manifest> {
        let root = format!("workflow/{workflow}");
        inventory.reference(&root)?;
        let mut queue = vec![(root, Vec::<String>::new(), Vec::<String>::new(), false)];
        let mut needs = Map::new();
        let mut visited = 0;
        while let Some((owner, path, mut ancestors, optional)) = queue.pop() {
            visited += 1;
            check(path.len() <= 32 && visited <= 4096)?;
            if ancestors.contains(&owner) {
                check(self.access.is_empty())?;
                continue;
            }
            ancestors.push(owner.clone());
            for a in self.access.iter().filter(|a| a.owner == owner) {
                check(name(&a.operation) && name(&a.resource) && name(&a.placement))?;
                let source = self.services.get(&a.service)?;
                let op = source.contracts.get(&a.operation).ok_or_else(denied)?;
                let mut reasons = ancestors.clone();
                if let Some((skill, pin)) = &a.skill {
                    let key = format!("skill/{skill}");
                    let entry = inventory.definitions.get(&key).ok_or_else(denied)?;
                    check(&entry.version == pin && entry.effects.contains(&a.capability()))?;
                    reasons.push(key)
                }
                reasons.push(a.service.clone());
                let mut path = path.clone();
                path.push(format!("{owner}/{}", a.placement));
                let mut targets = Map::from([(a.service.clone(), op.scopes.clone())]);
                for e in &self.services.edges {
                    if source.target.kind == Kind::Server
                        && source.target.id == e.server
                        && (e.selector == "*" || e.selector == a.operation)
                    {
                        targets
                            .entry(format!("connected-app/{}", e.app))
                            .or_default()
                            .extend(e.scopes.clone());
                    }
                }
                for (key, scopes) in targets {
                    let def = self.services.get(&key)?;
                    let n = Need {
                        binding_revision: git::digest(&(
                            &inventory.release,
                            &reasons
                                .iter()
                                .map(|k| inventory.definitions.get(k).map(|d| &d.version))
                                .collect::<Vec<_>>(),
                            a,
                        ))?,
                        path: path.clone(),
                        target: def.target.clone(),
                        source: a.service.clone(),
                        audience: def.audience.clone(),
                        operation: a.operation.clone(),
                        resource: a.resource.clone(),
                        scopes,
                        reasons: reasons.clone(),
                        conditional: a.conditional || optional,
                    };
                    let slot = (path.clone(), a.service.clone(), a.operation.clone(), key);
                    if let Some(old) = needs.insert(slot, n.clone()) {
                        check(old == n)?;
                    }
                    check(needs.len() <= 1024)?;
                }
            }
            for e in inventory.uses.iter().filter(|e| e.owner.key == owner) {
                if !matches!(e.role, UseRole::Tool | UseRole::Step | UseRole::Dependency)
                    || !matches!(
                        e.target.key.split('/').next(),
                        Some("workflow" | "agent" | "tool" | "function" | "step-definition")
                    )
                {
                    continue;
                }
                check(queue.len() + visited < 4096)?;
                let mut child = path.clone();
                child.push(format!("{owner}/{}", e.placement));
                queue.push((
                    e.target.key.clone(),
                    child,
                    ancestors.clone(),
                    optional || e.role == UseRole::Tool,
                ));
            }
        }
        let needs = needs.into_values().collect::<Vec<_>>();
        let revision = git::digest(&(workflow, inventory.snapshot_id()?, &needs))?;
        Ok(Manifest {
            workflow: workflow.into(),
            revision,
            needs,
        })
    }
}
impl<S: RunStore> Application<'_, S> {
    pub fn service_manifest(&self, workflow: &str) -> Result<Manifest> {
        self.settings
            .selected
            .plan
            .compile(&self.composition_inventory()?, workflow)
    }
}
