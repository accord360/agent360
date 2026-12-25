use super::routes::Routes;
use agent360_sdk::{ProjectTrigger, Result, project_source};

pub(crate) fn trigger(routes: &mut Routes) -> Result<Option<ProjectTrigger>> {
    let settings = routes.settings("lead-import", project_source!("triggers/lead_import.rs"))?;
    Ok(settings.map(|input| input.build()))
}
