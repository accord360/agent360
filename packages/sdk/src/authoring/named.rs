//! Type-checked selections shared by generated declarations and explicit builders.
use super::{AgentWorkspace, ConnectedApp, McpServer, Sandbox, Skill};
use crate::{
    Error, JsonSchema, ProjectBuilder, ProjectMemory, ProjectSource, ProjectStorage, ProjectTable,
    Result, StoragePlan,
};

impl ProjectBuilder {
    pub fn select_named(self, select: fn(Self) -> Result<Self>) -> Result<Self> {
        select(self)
    }
}

/// A declaration is inert until explicitly selected by a project.
pub struct Named<T> {
    pub name: &'static str,
    pub source: ProjectSource,
    pub value: T,
}

impl<T> Named<T> {
    pub fn new(name: &'static str, source: ProjectSource, value: T) -> Self {
        Self {
            name,
            source,
            value,
        }
    }
    fn check(&self, key: &str) -> Result<()> {
        if self.name != key || self.name.trim().is_empty() {
            return Err(Error(format!(
                "configured identity does not match declaration {}",
                self.name
            )));
        }
        Ok(())
    }
}

macro_rules! identified {
    ($ty:ty,$select:ident,$add:ident) => {
        impl Named<$ty> {
            pub fn $select(self, builder: ProjectBuilder) -> Result<ProjectBuilder> {
                self.check(self.value.id.as_ref())?;
                Ok(builder.$add(self.value, self.source))
            }
        }
    };
}
identified!(McpServer, select_mcp_server, mcp_server);
identified!(ConnectedApp, select_connected_app, connected_app);
identified!(AgentWorkspace, select_workspace, workspace);
identified!(Sandbox, select_sandbox, sandbox);

impl Named<Skill> {
    pub fn select_skill(self, builder: ProjectBuilder) -> Result<ProjectBuilder> {
        Ok(builder.skill(self.name, self.value, self.source))
    }
}

/// The row type and any parent relationship belong to the declaration.
/// The stable table ID is supplied once, by the named selection.
pub struct DataTable<T>(ProjectTable<T>);
impl<T> Default for DataTable<T> {
    fn default() -> Self {
        Self::new()
    }
}
impl<T> DataTable<T> {
    pub fn new() -> Self {
        Self(ProjectTable::new(""))
    }
    pub fn belongs_to<P: 'static>(self, parent: &'static str) -> Self {
        Self(self.0.belongs_to::<P>(parent))
    }
    pub fn named(mut self, name: &str) -> ProjectTable<T> {
        self.0.id = name.into();
        self.0
    }
}
impl<T: JsonSchema + 'static> Named<DataTable<T>> {
    pub fn select_data_table(self, builder: ProjectBuilder) -> Result<ProjectBuilder> {
        Ok(builder.table(self.value.named(self.name), self.source))
    }
}

/// The project supplies an offline factory and deployment constraints.
/// No physical connection is opened while a component is being selected.
pub struct ApplicationStorage {
    pub requirements: ProjectStorage,
    pub plan: StoragePlan,
    durable_rows: Option<StoragePlan>,
}
impl ApplicationStorage {
    pub fn new(requirements: ProjectStorage, plan: StoragePlan) -> Self {
        Self {
            requirements,
            plan,
            durable_rows: None,
        }
    }
    /// Select the durable backend only if a workflow actually requests table handles.
    pub fn with_table_storage(mut self, plan: StoragePlan) -> Self {
        self.durable_rows = Some(plan);
        self
    }
}
impl Named<ApplicationStorage> {
    pub fn select_storage(self, mut builder: ProjectBuilder) -> Result<ProjectBuilder> {
        self.check(self.value.requirements.id)?;
        self.check(self.value.plan.id)?;
        if let Some(plan) = self.value.durable_rows {
            self.check(plan.id)?;
            plan.validate()?;
            if !plan.require_durable
                || !plan
                    .roles
                    .iter()
                    .any(|(role, _)| *role == crate::StorageRole::Tables)
            {
                return Err(Error("table storage requires durable table roles".into()));
            }
            builder.table_plan = Some(plan);
        }
        Ok(builder.registered_storage(self.value.requirements, self.value.plan, self.source))
    }
}

#[derive(Clone, Copy)]
pub struct ShortTerm {
    count: usize,
    thread: bool,
}
impl ShortTerm {
    pub fn history(count: usize) -> Self {
        Self {
            count,
            thread: false,
        }
    }
    pub fn thread_scoped(mut self) -> Self {
        self.thread = true;
        self
    }
}

#[derive(Default)]
pub enum LongTerm {
    #[default]
    Off,
    Facts(crate::knowledge::FactPolicy),
}
impl LongTerm {
    pub fn off() -> Self {
        Self::Off
    }
}
/// Retention of chat history never enables persistent facts.
pub struct AgentMemory {
    storage: String,
    short: ShortTerm,
    long: LongTerm,
}
impl AgentMemory {
    pub fn new(storage: &str) -> Self {
        Self {
            storage: storage.into(),
            short: ShortTerm::history(0),
            long: LongTerm::off(),
        }
    }
    pub fn short_term(mut self, settings: ShortTerm) -> Self {
        self.short = settings;
        self
    }
    pub fn long_term(mut self, settings: LongTerm) -> Self {
        self.long = settings;
        self
    }
    pub fn named(self, id: &str) -> ProjectMemory {
        let mut memory = ProjectMemory::new(id, &self.storage).history(self.short.count);
        if self.short.thread {
            memory = memory.thread_scoped();
        }
        match self.long {
            LongTerm::Facts(mut policy) => {
                policy.memory = id.into();
                memory.facts(policy)
            }
            LongTerm::Off => memory,
        }
    }
}
impl Named<AgentMemory> {
    pub fn select_memory(self, builder: ProjectBuilder) -> Result<ProjectBuilder> {
        Ok(builder.memory(self.value.named(self.name), self.source))
    }
}

/// Facts always belong to the current project, subject, agent and private thread.
pub struct Scope(());
impl Scope {
    pub fn project_user_agent_thread() -> Self {
        Self(())
    }
}
impl LongTerm {
    pub fn facts<T: JsonSchema + serde::de::DeserializeOwned>() -> Self {
        Self::Facts(crate::knowledge::FactPolicy {
            memory: String::new(),
            read: false,
            write: false,
            scoped: false,
            max_entries: 0,
            validate: |v| serde_json::from_value::<T>(v.clone()).is_ok(),
            working: crate::knowledge::WorkingPolicy {
                schema: serde_json::json!(schemars::schema_for!(T)),
                retention_seconds: 0,
                semantic: None,
            },
        })
    }
    fn setting(mut self, update: impl FnOnce(&mut crate::knowledge::FactPolicy)) -> Self {
        if let Self::Facts(facts) = &mut self {
            update(facts)
        }
        self
    }
    pub fn scope(self, _: Scope) -> Self {
        self.setting(|c| c.scoped = true)
    }
    pub fn read(self, on: bool) -> Self {
        self.setting(|c| c.read = on)
    }
    pub fn write_after_reply(self, on: bool) -> Self {
        self.setting(|c| c.write = on)
    }
    pub fn retention_days(self, n: u64) -> Self {
        self.setting(|c| c.working.retention_seconds = n.saturating_mul(86400))
    }
    pub fn max_entries(self, n: usize) -> Self {
        self.setting(|c| c.max_entries = n)
    }
    pub fn semantic(self, settings: crate::knowledge::SemanticRecall) -> Self {
        self.setting(|c| c.working.semantic = Some(settings))
    }
}

/// Typed authoring boundary for the existing Model binding. The provider,
/// options and project limits still use the same resolver and runtime evidence.
pub struct ModelProfile<T = ()> {
    binding: fn(&T) -> crate::Model,
    inputs: Vec<crate::ProjectResource>,
}
impl<T: 'static> ModelProfile<T> {
    pub fn from_binding(binding: fn(&T) -> crate::Model) -> Self {
        Self {
            binding,
            inputs: vec![],
        }
    }
    pub fn shared_defaults(mut self, source: ProjectSource) -> Self {
        self.inputs.push(
            crate::ProjectResource::new(
                "settings",
                "model-defaults",
                source,
                serde_json::json!({}),
            )
            .writer(crate::SourceWriter::Rust),
        );
        self
    }
    pub fn fixture(mut self, source: ProjectSource) -> Self {
        self.inputs.push(
            crate::ProjectResource::new("fixtures", "models", source, serde_json::json!({}))
                .read_only("Offline provider implementations"),
        );
        self
    }
    pub fn resolve(&self, settings: &T) -> crate::Model {
        (self.binding)(settings)
    }
}
impl<T: 'static> Named<ModelProfile<T>> {
    pub fn select_model_profile(mut self, mut builder: ProjectBuilder) -> Result<ProjectBuilder> {
        for resource in self.value.inputs.drain(..) {
            builder = builder.supporting(resource)?;
        }
        let Self {
            name,
            value,
            source,
        } = self;
        if let Some(local) = (&() as &dyn std::any::Any).downcast_ref::<T>() {
            return Ok(builder.model(name, value.resolve(local), source));
        }
        Ok(builder.on_binding(name, move |b, input: &T| {
            Ok(b.model(name, value.resolve(input), source))
        }))
    }
}

impl Named<crate::Observability> {
    pub fn select_observability(self, mut builder: ProjectBuilder) -> Result<ProjectBuilder> {
        self.value.validate()?;
        if builder.signals.replace(self.value).is_some() {
            return Err(Error("select only one observability configuration".into()));
        }
        Ok(builder.resource(
            crate::ProjectResource::new(
                "observability",
                self.name,
                self.source,
                serde_json::json!({"type":"object","properties":{"policy":{"const":self.value}}}),
            )
            .writer(crate::SourceWriter::Rust),
        ))
    }
}
