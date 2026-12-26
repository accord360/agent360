//! Optional privileged deployment controller. A configured service, never
//! browser input, selects the candidate and attests its ready worker.
use super::*;
use crate::{Application, VerifiedCaller};
use agent360_core::RunStore;
use serde_json::{Value, json};
use std::sync::Arc;

pub trait StudioController: Send + Sync {
    /// Authenticate the current caller, load one retained destination worker
    /// and bind its release host to this request. Do not deploy here.
    fn candidate(
        &self,
        workspace: &Workspace,
        application: &str,
        actor: &VerifiedCaller,
    ) -> Result<Destination>;
}
impl std::fmt::Debug for dyn StudioController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StudioController")
    }
}
pub struct Destination {
    pub workspace: Workspace,
    pub host: Arc<dyn ReleaseHost>,
    pub reference: Reference,
    pub configuration: String,
    pub evidence: Evidence,
}
impl Prepared {
    /// Emit the worker's measured identity to the trusted controller.
    pub fn destination(&self, host: Arc<dyn ReleaseHost>) -> Destination {
        Destination {
            workspace: self.workspace.clone(),
            host,
            reference: self.reference.clone(),
            configuration: self.configuration.clone(),
            evidence: self.evidence.clone(),
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmation {
    ticket: String,
    discard: BTreeSet<String>,
}

impl<S: RunStore> Application<'_, S> {
    pub fn deployment_enabled(&self) -> bool {
        self.settings.studio_controller.is_some()
    }
    pub fn deployment(
        &self,
        actor: &VerifiedCaller,
        confirm: Option<Confirmation>,
    ) -> Result<Value> {
        let workspace = self.workspace();
        let application = self.application_name();
        let destination = self
            .settings
            .studio_controller
            .as_ref()
            .ok_or_else(unavailable)?
            .candidate(workspace, application, actor)?;
        let host = destination.host;
        let publisher = host.publisher().ok_or_else(unavailable)?;
        let target = publisher.target()?;
        let r = destination.reference;
        destination.evidence.require_clean(&r.build)?;
        if &destination.workspace != workspace
            || actor.id() != publisher.actor()
            || &target.workspace != workspace
            || target.application != application
            || r.build.application != application
            || r.build.repository != target.repository
            || r.build.root != target.root
            || destination.configuration.len() != 64
            || !destination
                .configuration
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
        {
            return Err(unavailable());
        }
        let env = Environment::project(
            self.runtime.store().state_store().ok_or_else(unavailable)?,
            workspace,
            application,
            host.as_ref(),
        )?;
        env.allow(Action::Promote)?;
        let active = env.active()?;
        let predecessor = active.as_ref().map(|r| r.activation.generation);
        let comparison = if env.load()?.1.authority.is_none() {
            Some(env.compare_migration(&r)?)
        } else {
            None
        };
        let ticket = git::digest(&(
            actor.id(),
            &target,
            &r,
            &destination.configuration,
            &active,
            &comparison,
        ))?;
        let Some(confirm) = confirm else {
            return Ok(
                json!({"ticket":ticket,"repository":target.repository,"root":target.root,"branch":target.branch,
                "workspace":workspace,"commit":r.build.commit,"artifact":r.build.artifact,
                "settings":r.settings,"active":active.map(|r|r.activation.release.build.commit),"comparison":comparison}),
            );
        };
        if confirm.ticket != ticket || (comparison.is_none() && !confirm.discard.is_empty()) {
            return Err(unavailable());
        }
        let plan = comparison.map(|c| Resolution {
            revision: c.revision,
            discard: confirm.discard,
        });
        let worker = Prepared {
            workspace: workspace.clone(),
            reference: r,
            configuration: destination.configuration,
            evidence: destination.evidence,
        };
        let result = env.publish(predecessor, &worker, plan)?;
        Ok(
            json!({"generation":result.activation.generation,"commit":result.activation.release.build.commit,"audit":result.activation.audit_id}),
        )
    }
}
