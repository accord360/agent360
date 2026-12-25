//! Minimal runtime identity records. Authentication and business profiles stay with the host.
use crate::{Application, VerifiedCaller, constants};
use agent360_core::{Error, Result, RunStore, telemetry};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeUser {
    #[serde(alias = "id")]
    pub user_id: String,
    pub application: String,
    pub principal: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceUser {
    pub user_id: String,
    pub application: String,
    pub surface: String,
    pub installation: String,
    pub external_user: String,
    pub principal: String,
}
fn key(parts: &[&str]) -> String {
    serde_json::to_string(parts).expect("identity key serialization")
}
impl<S: RunStore> Application<'_, S> {
    pub fn ensure_user(&self, caller: &VerifiedCaller) -> Result<RuntimeUser> {
        agent360_core::telemetry::observe(agent360_core::telemetry::IDENTITY, || {
            let store = self
                .runtime
                .store()
                .state_store()
                .ok_or_else(|| Error("runtime identity state capability unavailable".into()))?;
            let key = key(&[&self.settings.application, caller.id()]);
            for _ in 0..16 {
                if let Some(saved) = store.load(constants::USERS_SCOPE, &key)? {
                    return serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()));
                }
                let user = RuntimeUser {
                    user_id: telemetry::TraceContext::fresh().trace_id,
                    application: self.settings.application.clone(),
                    principal: caller.id().into(),
                };
                match store.compare_exchange(
                    constants::USERS_SCOPE,
                    &key,
                    None,
                    serde_json::to_value(&user).map_err(|e| Error(e.to_string()))?,
                ) {
                    Ok(_) => return Ok(user),
                    Err(e) if e.0 == "stale state revision" => {
                        telemetry::metrics::retry(telemetry::IDENTITY);
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            }
            Err(Error("identity registration contention".into()))
        })
    }
    /// Call only after verifying the app principal AND the external surface identity.
    /// Existing bindings cannot be transferred by this API.
    pub fn bind_surface_user(
        &self,
        caller: &VerifiedCaller,
        surface: &str,
        installation: &str,
        external_user: &str,
    ) -> Result<SurfaceUser> {
        agent360_core::telemetry::observe(agent360_core::telemetry::IDENTITY, || {
            self.surface(surface)?;
            if installation.trim().is_empty() || external_user.trim().is_empty() {
                return Err(Error(
                    "surface identity requires installation and external user".into(),
                ));
            }
            let user = self.ensure_user(caller)?;
            let store = self
                .runtime
                .store()
                .state_store()
                .ok_or_else(|| Error("identity state unavailable".into()))?;
            let key = key(&[
                &self.settings.application,
                surface,
                installation,
                external_user,
            ]);
            for _ in 0..16 {
                if let Some(saved) = store.load(constants::SURFACE_USERS_SCOPE, &key)? {
                    let binding: SurfaceUser =
                        serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?;
                    if binding.user_id != user.user_id || binding.principal != caller.id() {
                        return Err(Error(
                            "surface identity is already bound to another user".into(),
                        ));
                    }
                    return Ok(binding);
                }
                let binding = SurfaceUser {
                    user_id: user.user_id.clone(),
                    application: self.settings.application.clone(),
                    surface: surface.into(),
                    installation: installation.into(),
                    external_user: external_user.into(),
                    principal: caller.id().into(),
                };
                match store.compare_exchange(
                    constants::SURFACE_USERS_SCOPE,
                    &key,
                    None,
                    serde_json::to_value(&binding).map_err(|e| Error(e.to_string()))?,
                ) {
                    Ok(_) => return Ok(binding),
                    Err(e) if e.0 == "stale state revision" => {
                        telemetry::metrics::retry(telemetry::IDENTITY);
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            }
            Err(Error("surface identity registration contention".into()))
        })
    }
    /// Resolve a signature/installation-verified identity, never a body assertion.
    pub fn resolve_surface_user(
        &self,
        surface: &str,
        installation: &str,
        external_user: &str,
    ) -> Result<VerifiedCaller> {
        agent360_core::telemetry::observe(agent360_core::telemetry::IDENTITY, || {
            self.surface(surface)?;
            let store = self
                .runtime
                .store()
                .state_store()
                .ok_or_else(|| Error("identity state unavailable".into()))?;
            let key = key(&[
                &self.settings.application,
                surface,
                installation,
                external_user,
            ]);
            let saved = store
                .load(constants::SURFACE_USERS_SCOPE, &key)?
                .ok_or_else(|| Error("surface identity is not bound".into()))?;
            let binding: SurfaceUser =
                serde_json::from_value(saved.value).map_err(|e| Error(e.to_string()))?;
            let caller = VerifiedCaller::new(binding.principal)?;
            let user = self.ensure_user(&caller)?;
            if user.user_id != binding.user_id {
                return Err(Error("surface identity canonical user mismatch".into()));
            }
            Ok(caller)
        })
    }
}

impl<S: RunStore> Application<'_, S> {
    /// Additional host policy only. Never substitutes for authentication or ownership.
    pub fn authorize(&self, caller: &VerifiedCaller, operation: crate::Operation) -> Result<()> {
        if let Some(policy) = &self.authorizer {
            let request = crate::AccessRequest {
                application: self.application_key().to_owned(),
                subject: caller.id().to_owned(),
                operation,
            };
            if !policy
                .check(&request)
                .is_some_and(|grant| grant.permits(&request))
            {
                return Err(Error("operation denied".into()));
            }
        }
        Ok(())
    }
}
