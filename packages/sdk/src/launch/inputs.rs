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
