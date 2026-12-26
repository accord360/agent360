//! Bind runtime configuration and project membership once, after registration.
use super::*;
use crate::releases::{Environment, Prepared, ProjectEnvironment};
use git::{Evidence, RunPin, drift, executable_digest};

#[derive(Debug, Clone)]
pub struct LocalSource {
    pub repository: String,
    pub root: String,
    pub evidence: Evidence,
}

impl<S: RunStore> Application<'_, S> {
    fn configuration_digest(&self, settings: &str) -> Result<String> {
        let s = &self.settings;
        // Binding revision is an opaque version ID, never credential material.
        git::digest(&(
            settings,
            &s.release,
            &s.call_ceilings,
            &s.declared_call_limits,
            s.run_timeout_ms,
            s.storage_durable,
            &s.ready_tables,
            &s.binding_revision,
        ))
    }
    pub fn prepare_release(
        &self,
        reference: &git::Reference,
        evidence: Evidence,
    ) -> Result<Prepared> {
        evidence.require_clean(&reference.build)?;
        if self
            .serving_release()
            .is_some_and(|p| p.evidence != evidence)
        {
            return Err(drift());
        }
        if let Some(s) = &self.settings.local_source
            && (s.evidence != evidence
                || s.root != reference.build.root
                || s.repository != reference.build.repository)
        {
            return Err(drift());
        }
        if reference.build.artifact != executable_digest()? {
            return Err(drift());
        }
        self.git_candidate(reference.build.clone())?
            .verify(reference)?;
        Ok(Prepared {
            workspace: self.workspace.clone(),
            reference: reference.clone(),
            configuration: self.configuration_digest(&reference.settings)?,
            evidence,
        })
    }
    pub(crate) fn project_environment(&self) -> Result<Option<ProjectEnvironment<'_>>> {
        self.settings
            .release_host
            .as_ref()
            .map(|host| {
                Environment::project(
                    self.runtime.store().state_store().ok_or_else(drift)?,
                    self.workspace(),
                    self.application_name(),
                    host.as_ref(),
                )
            })
            .transpose()
    }
    fn require_deployment_host(&self) -> Result<()> {
        if self.settings.release_host.is_none()
            && let Some(store) = self.runtime.store().state_store()
        {
            let scope = self.scope()?;
            let linked = if let Some(db) = store.catalog() {
                db.git_authority(&scope)?
            } else {
                crate::releases::reviewed::has_authority(
                    store,
                    &self.workspace,
                    self.application_name(),
                    &scope,
                )?
            };
            if linked {
                return Err(Error(
                    "linked project requires a verified deployment worker".into(),
                ));
            }
        }
        Ok(())
    }
    pub(crate) fn initialize_release(&mut self) -> Result<()> {
        self.require_deployment_host()?;
        if self.settings.release_host.is_some() && self.settings.git_releases.is_none() {
            return Err(drift());
        }
        if !self.git_linked() {
            return Ok(());
        }
        let artifact = executable_digest()?;
        let generation = self.snapshot(None)?.generation;
        let workspace = self.workspace.clone();
        let application = self.application_name().to_owned();
        let pin = if let Some(view) = &self.settings.git_releases {
            let a = &view.active;
            let r = &a.release;
            if let Some(s) = &self.settings.local_source {
                s.evidence.require_clean(&r.build)?;
                if s.root != r.build.root || s.repository != r.build.repository {
                    return Err(drift());
                }
            }
            if r.build.artifact != artifact {
                return Err(drift());
            }
            RunPin {
                workspace,
                application,
                generation,
                release_id: a.audit_id.clone(),
                repository: Some(r.build.repository.clone()),
                root: Some(r.build.root.clone()),
                artifact,
                evidence: Evidence {
                    commit: Some(r.build.commit.clone()),
                    state: git::BuildState::Clean,
                },
                configuration: self.configuration_digest(&r.settings)?,
                settings: r.settings.clone(),
                manifest: r.manifest.clone(),
                reviewed: true,
            }
        } else {
            let source = self.settings.local_source.as_ref();
            let settings = git::digest(&self.definitions())?;
            let configuration = self.configuration_digest(&settings)?;
            let manifest = git::digest(&(&settings, self.source_manifest()?))?;
            let mut evidence = source.map(|s| s.evidence.clone()).unwrap_or_default();
            if let Some(s) = source {
                git::Build::validate_project(
                    &application,
                    &s.repository,
                    &s.root,
                    evidence.commit.as_deref(),
                )?;
            }
            if evidence.commit.is_none() {
                evidence.state = git::BuildState::Unknown;
            }
            let release_id = git::digest(&(
                &workspace,
                &application,
                &artifact,
                &configuration,
                &manifest,
                source.map(|s| (&s.repository, &s.root)),
                &evidence,
                generation,
            ))?;
            RunPin {
                workspace,
                application,
                generation,
                release_id,
                repository: source.map(|s| s.repository.clone()),
                root: source.map(|s| s.root.clone()),
                evidence,
                artifact,
                settings,
                configuration,
                manifest,
                reviewed: false,
            }
        };
        self.serving = Some(pin);
        Ok(())
    }
    pub fn serving_release(&self) -> Option<&RunPin> {
        self.serving.as_ref()
    }
    pub fn release_ready(&self) -> Result<()> {
        self.require_deployment_host()?;
        if let Some(env) = self.project_environment()? {
            env.admit("", self.serving_release().ok_or_else(drift)?, false)?;
        }
        Ok(())
    }
    pub(crate) fn admit_release(
        &self,
        id: &str,
        ctx: &mut Invocation,
        resuming: bool,
    ) -> Result<()> {
        self.require_deployment_host()?;
        let Some(pin) = self.serving_release() else {
            if self.git_linked() || ctx.release_pin.is_some() {
                return Err(drift());
            }
            return Ok(());
        };
        if resuming && ctx.release_pin.is_none()
            || ctx.release_pin.as_ref().is_some_and(|old| old != pin)
            || ctx.config_generation.is_some_and(|g| g != pin.generation)
        {
            return Err(Error(
                "original release worker or configuration unavailable".into(),
            ));
        }
        if let Some(env) = self.project_environment()? {
            env.admit(ctx.control_root.as_deref().unwrap_or(id), pin, resuming)?;
        }
        ctx.release_pin = Some(pin.clone());
        ctx.config_generation = Some(pin.generation);
        Ok(())
    }
    pub(crate) fn check_saved_release(&self, run: &crate::GraphRun) -> Result<()> {
        self.admit_release(&run.id, &mut run.context.clone(), true)
    }
}
