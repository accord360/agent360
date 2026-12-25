use super::routes::Routes;
use agent360_sdk::{ProjectTrigger, Result, project_source};

pub(crate) fn trigger(routes: &mut Routes) -> Result<Option<ProjectTrigger>> {
    let settings = routes.settings(
        "discount-request",
        project_source!("triggers/discount_request.rs"),
    )?;
    Ok(settings.map(|input| input.build()))
}
