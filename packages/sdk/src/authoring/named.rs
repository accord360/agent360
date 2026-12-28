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
    defaults: ProfileDefaults,
    inputs: Vec<crate::ProjectResource>,
}
impl<T: 'static> ModelProfile<T> {
    pub fn from_binding(binding: fn(&T) -> crate::Model) -> Self {
        Self {
            binding,
            defaults: Default::default(),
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
    pub fn defaults(mut self, defaults: ProfileDefaults) -> Self {
        self.defaults = defaults;
        self
    }
    pub fn resolve(&self, settings: &T) -> crate::Model {
        let mut m = (self.binding)(settings);
        let mut p = m.profile.take().unwrap_or_else(|| self.defaults.clone());
        if let Some(options) = p.options.take() {
            m = m.options(options)
        }
        if let Some(thinking) = p.thinking.take() {
            m.options.thinking = thinking
        }
        if let Some(limit) = p.ceiling {
            let limits = m.deployment.get_or_insert((limit, Default::default()));
            limits.0 = limits.0.min(limit);
        }
        for &op in &p.needs.operations {
            m = m.require(op)
        }
        m.profile = Some(p);
        m
    }
}
impl<T: 'static> Named<ModelProfile<T>> {
    pub fn select_model_profile(mut self, mut builder: ProjectBuilder) -> Result<ProjectBuilder> {
        builder.profile_inputs.insert(
            format!("model-choice/{}", self.name),
            self.value
                .inputs
                .iter()
                .map(crate::ProjectResource::key)
                .collect(),
        );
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
use crate::{GenerationOptions, Thinking};
use agent360_core::{ModelNeeds, Preference};

/// Shared settings are copied into each declaration. Only ceilings and
/// requirements accumulate. Explicit thinking(None) clears the inherited level.
#[derive(Clone, Default)]
pub struct ProfileDefaults {
    pub(crate) options: Option<GenerationOptions>,
    pub(crate) thinking: Option<Option<Thinking>>,
    pub(crate) tokens: Option<u32>,
    pub(crate) ceiling: Option<usize>,
    pub(crate) needs: ModelNeeds,
    pub(crate) binding: Option<String>,
}
impl ProfileDefaults {
    pub fn options(mut self, value: GenerationOptions) -> Self {
        self.needs.include(&ModelNeeds {
            operations: value.required_operations.clone(),
            ..Default::default()
        });
        self.options = Some(value);
        self
    }
    pub fn thinking(mut self, value: Option<Thinking>) -> Self {
        self.thinking = Some(value);
        self
    }
    pub fn output_limit(mut self, max: u32) -> Self {
        self.tokens = Some(self.tokens.unwrap_or(max).min(max));
        self
    }
    pub fn call_ceiling(mut self, max: usize) -> Self {
        self.ceiling = Some(self.ceiling.unwrap_or(max).min(max));
        self
    }
    pub fn require(mut self, needs: ModelNeeds) -> Self {
        self.needs.include(&needs);
        self
    }
    pub fn prefer_latency(mut self, hint: Preference) -> Self {
        self.needs.latency = Some(hint);
        self
    }
    pub fn prefer_cost(mut self, hint: Preference) -> Self {
        self.needs.cost = Some(hint);
        self
    }
    pub fn binding(mut self, id: impl Into<String>) -> Self {
        self.binding = Some(id.into());
        self
    }
}
impl crate::Model {
    pub(crate) fn validate_profile(&self, key: &str) -> Result<()> {
        let Some(p) = &self.profile else {
            return Ok(());
        };
        let invalid = |field: &str| Error(format!("invalid {field} for {key}"));
        if self.id.trim().is_empty() || self.id.len() > 256 || self.id.chars().any(char::is_control)
        {
            return Err(invalid("model ID"));
        }
        if p.binding.as_ref().is_some_and(|s| {
            s.is_empty()
                || s.len() > 128
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
        }) {
            return Err(invalid("binding"));
        }
        if p.ceiling == Some(0) || self.deployment.as_ref().is_some_and(|(v, _)| *v == 0) {
            return Err(invalid("call ceiling"));
        }
        if p.tokens == Some(0)
            || self.options.max_output_tokens == Some(0)
            || self
                .options
                .max_output_tokens
                .zip(p.tokens)
                .is_some_and(|(n, m)| n > m)
        {
            return Err(invalid("output limit"));
        }
        if self
            .options
            .temperature
            .is_some_and(|t| !(0.0..=2.).contains(&t))
            || self.options.top_p.is_some_and(|t| !(0.0..=1.).contains(&t))
        {
            return Err(invalid("sampling"));
        }
        Ok(())
    }
}

/// A host supplies a client once. An offline selection has no provider credentials.
pub enum ModelBinding {
    Fixture,
    Provider {
        provider: std::sync::Arc<dyn crate::ModelProvider>,
        model: String,
    },
}
impl ModelBinding {
    pub fn live(&self) -> bool {
        matches!(self, Self::Provider { .. })
    }
    pub fn primary(
        &self,
        fixture: impl FnOnce() -> crate::Model,
        defaults: impl FnOnce(&str) -> ProfileDefaults,
    ) -> crate::Model {
        match self {
            Self::Fixture => fixture(),
            Self::Provider { provider, model } => ModelProfile::from_binding(
                |b: &(std::sync::Arc<dyn crate::ModelProvider>, String)| {
                    crate::Model::shared(b.0.clone(), b.1.clone())
                },
            )
            .defaults(defaults(model))
            .resolve(&(provider.clone(), model.clone())),
        }
    }
}
/// Host-only alternate selected through the same named model_profile entry.
/// A fixture host records the source without constructing or exposing a live model.
pub struct ProviderProfile {
    id: &'static str,
    defaults: ProfileDefaults,
    source: ProjectSource,
}
impl ProviderProfile {
    pub fn new(id: &'static str, defaults: ProfileDefaults, source: ProjectSource) -> Self {
        Self {
            id,
            defaults,
            source,
        }
    }
}
impl Named<ProviderProfile> {
    pub fn select_model_profile(self, mut builder: ProjectBuilder) -> Result<ProjectBuilder> {
        let Self {
            name,
            source,
            value,
        } = self;
        let mut profile =
            ModelProfile::from_binding(|b: &(std::sync::Arc<dyn crate::ModelProvider>, String)| {
                crate::Model::shared(b.0.clone(), b.1.clone())
            })
            .defaults(value.defaults)
            .shared_defaults(value.source);
        // Keep this distinction stable across fixture and live builds.
        builder
            .alternate_profiles
            .insert(format!("model-choice/{name}"));
        builder.profile_inputs.insert(
            format!("model-choice/{name}"),
            profile
                .inputs
                .iter()
                .map(crate::ProjectResource::key)
                .collect(),
        );
        for r in profile.inputs.drain(..) {
            builder = builder.supporting(r)?;
        }
        Ok(builder.on_binding(name, move |b, input: &ModelBinding| {
            Ok(match input {
                ModelBinding::Fixture => b.inactive_profile(name, source),
                ModelBinding::Provider { provider, .. } => b.model(
                    name,
                    profile.resolve(&(provider.clone(), value.id.to_owned())),
                    source,
                ),
            })
        }))
    }
}
