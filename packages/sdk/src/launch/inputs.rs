//! Declare deployment inputs once and reuse the typed handles at launch.
use crate::{
    ApplicationDefinition, Result,
    settings::{EnvField, Profile, Requirement, ResolvedSettings},
};

type Declare = Box<dyn FnOnce(&mut ApplicationDefinition) -> Result<()>>;
type Select = Box<dyn Fn(&ResolvedSettings, &mut Profile)>;

#[derive(Default)]
pub struct Inputs {
    declarations: Vec<Declare>,
    selectors: Vec<Select>,
}
impl Inputs {
    /// Register the standard process deadline. Zero explicitly disables it.
    pub fn run_timeout(&mut self, name: &'static str) -> EnvField<Option<u64>> {
        self.field(
            "Run control",
            EnvField::new(
                name,
                "Root run time limit in milliseconds; 0 disables the default deadline.",
                |value| value.parse::<u64>().ok().map(|ms| (ms > 0).then_some(ms)),
            )
            .with_default(
                crate::RuntimeSettings::default()
                    .run_timeout_ms
                    .unwrap_or_default()
                    .to_string(),
            ),
            Requirement::Optional,
        )
    }

    /// Resolve linked source identity without reading credentials or the
    /// working tree. Evidence is always from the calling project's build.
    pub fn local_source(
        &mut self,
        build: super::BuildInputs,
        key: &'static str,
        repository: &'static str,
        root: &'static str,
    ) -> EnvField<crate::LocalSource> {
        self.field(
            "Project source",
            EnvField::new(
                "AGENT360_LOCAL_REPOSITORY",
                "Stable repository identity for linked builds.",
                move |value| {
                    crate::git::Build::validate_project(key, value, root, None).ok()?;
                    Some(crate::LocalSource {
                        repository: value.into(),
                        root: root.into(),
                        evidence: build.evidence(),
                    })
                },
            )
            .with_default(repository),
            Requirement::Optional,
        )
    }

    /// Bind typed settings and optional storage before calling the project's
    /// resource factories. Standard runtime settings apply after installation.
    pub fn application(
        self,
        inventory: crate::ProjectBuilder,
        tables: bool,
        timeout: EnvField<Option<u64>>,
        source: EnvField<crate::LocalSource>,
        configure: impl FnOnce(
            crate::ProjectBuilder,
            &ResolvedSettings,
            &mut crate::LaunchConfig,
            &crate::StorageServices,
            &crate::Workspace,
        ) -> Result<()>
        + 'static,
    ) -> Result<ApplicationDefinition> {
        let app = inventory.deployment(
            tables,
            move |inventory, settings, config, services, workspace| {
                configure(inventory, settings, config, services, workspace)?;
                config.runtime.run_timeout_ms = *settings.require(&timeout)?;
                config.runtime.local_source = Some(settings.require(&source)?.clone());
                Ok(())
            },
        )?;
        self.bind(app)
    }

    pub fn field<T: Send + Sync + Clone + 'static>(
        &mut self,
        owner: &'static str,
        field: EnvField<T>,
        requirement: Requirement,
    ) -> EnvField<T> {
        self.when(true, owner, field, requirement)
    }
    pub fn when<T: Send + Sync + Clone + 'static>(
        &mut self,
        enabled: bool,
        owner: &'static str,
        field: EnvField<T>,
        requirement: Requirement,
    ) -> EnvField<T> {
        if enabled {
            let declared = field.clone();
            self.declarations.push(Box::new(move |app| {
                app.settings().declare(owner, &declared, requirement)
            }));
        }
        field
    }
    pub fn selector<T: Send + Sync + Clone + 'static>(
        &mut self,
        owner: &'static str,
        field: EnvField<T>,
        select: impl Fn(&T, &mut Profile) + 'static,
    ) -> EnvField<T> {
        let declared = field.clone();
        self.declarations.push(Box::new(move |app| {
            app.settings()
                .selector(owner, &declared, Requirement::Optional)
        }));
        let selected = field.clone();
        self.selectors.push(Box::new(move |settings, profile| {
            if let Some(value) = settings.get(&selected) {
                select(value, profile)
            }
        }));
        field
    }
    pub fn flag(
        &mut self,
        owner: &'static str,
        flag: &'static str,
        field: EnvField<bool>,
    ) -> EnvField<bool> {
        let declared = field.clone();
        self.declarations
            .push(Box::new(move |app| app.api_flag(owner, flag, declared)));
        field
    }
    pub fn bind(self, mut app: ApplicationDefinition) -> Result<ApplicationDefinition> {
        for declare in self.declarations {
            declare(&mut app)?;
        }
        if !self.selectors.is_empty() {
            app.select_profile(move |settings, profile| {
                for select in &self.selectors {
                    select(settings, profile)
                }
            });
        }
        Ok(app)
    }
}
