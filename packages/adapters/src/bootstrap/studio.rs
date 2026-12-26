//! Explicit local Studio deployment settings. No runtime access from project source.
use super::{
    ApiIdentity, ApplicationDefinition, Command, Environment, Error, Result, SecretString,
    SettingOverrides,
};
use std::{ffi::OsString, path::Path};

pub struct DeveloperStudio<'a> {
    pub private_flag: &'a str,
    pub state: &'a Path,
    pub socket: &'a Path,
    pub local_env: &'a Path,
    pub studio_link: &'a str,
    pub retrieval_hint: &'a str,
}

struct TokenEnvironment<'a> {
    process: &'a dyn Environment,
    name: &'a str,
    token: Option<SecretString>,
}

impl Environment for TokenEnvironment<'_> {
    fn get(&self, name: &str) -> Option<OsString> {
        if name == self.name
            && let Some(token) = &self.token
        {
            return Some(token.expose().into());
        }
        self.process.get(name)
    }
}

fn local_token(env: &dyn Environment, name: &str, path: &Path) -> Result<Option<SecretString>> {
    if env.get(name).is_some() {
        return Ok(None);
    }
    let fail = || Error("cannot read selected Studio environment file".into());
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= 1024 * 1024 => {}
        _ => return Err(fail()),
    }
    let file = std::fs::File::open(path).map_err(|_| fail())?;
    let mut token = None;
    for entry in dotenvy::from_read_iter(file) {
        let (key, value) = entry.map_err(|_| fail())?;
        if key == name {
            token = (!value.is_empty()).then(|| SecretString::new(value))
        }
    }
    Ok(token)
}
impl ApplicationDefinition {
    /// Support a single-project developer socket or a loopback token fallback.
    /// Other commands and workspace launches never consult the local env file.
    pub fn run_with_studio(
        mut self,
        args: Vec<String>,
        env: &dyn Environment,
        studio: DeveloperStudio<'_>,
    ) -> Result<()> {
        let Command::Api(api) = Command::parse(
            args.clone(),
            self.listen,
            &self.flags.keys().cloned().collect(),
        )?
        else {
            return self.run_with(args, env, SettingOverrides::default());
        };
        let workspace = self.workspace != agent360_application::Workspace::default();
        let name = format!("{}STUDIO_TOKEN", self.environment_prefix);
        let private = match env
            .get(studio.private_flag)
            .as_deref()
            .map(std::ffi::OsStr::to_str)
        {
            None | Some(Some("0" | "")) => false,
            Some(Some("1")) => true,
            _ => return Err(Error("invalid private Studio mode".into())),
        };
        let token = if private {
            if workspace || !studio.socket.is_absolute() || !studio.state.is_absolute() {
                return Err(Error(
                    "private Studio requires dedicated standalone paths".into(),
                ));
            }
            #[cfg(not(unix))]
            return Err(Error("private Studio requires Unix sockets".into()));
            #[cfg(unix)]
            {
                let Some(ApiIdentity::DemoBearer { loopback_token, .. }) = &self.identity.api
                else {
                    return Err(Error(
                        "private Studio needs an explicit developer identity".into(),
                    ));
                };
                let read = |key: &str| {
                    env.get(key)
                        .map(|v| {
                            v.into_string()
                                .map_err(|_| Error("invalid credential encoding".into()))
                        })
                        .transpose()
                };
                let configured = read(&name)?.unwrap_or_default();
                let chat = read(&format!("{}TOKEN", self.environment_prefix))?;
                let token = super::developer::studio_token(
                    &configured,
                    chat.as_deref().unwrap_or_else(|| loopback_token.expose()),
                    studio.state,
                )?;
                let hint = if configured.is_empty() {
                    studio.retrieval_hint
                } else {
                    "custom Studio token active"
                };
                eprintln!("Studio {} — {hint}", studio.studio_link);
                self = self.with_studio_socket(studio.socket);
                Some(token)
            }
        } else if api.listen.ip().is_loopback() && !workspace {
            local_token(env, &name, studio.local_env)?
        } else {
            None
        };
        self.run_with(
            args,
            &TokenEnvironment {
                process: env,
                name: &name,
                token,
            },
            SettingOverrides::default(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    #[test]
    fn local_file_supplies_only_the_selected_token_and_never_beats_exported_values() -> Result<()> {
        let mut env = BTreeMap::new();
        let name = "TEST_STUDIO_TOKEN";
        let path = std::env::temp_dir().join(format!(
            "sdk-studio-{}-{}",
            std::process::id(),
            agent360_core::unix_time_ms()
        ));
        let mut file = std::fs::File::create_new(&path).unwrap();
        use std::io::Write;
        writeln!(file, "TEST_STUDIO_TOKEN=file-value\nOTHER=private").unwrap();
        let overlay = TokenEnvironment {
            process: &env,
            name,
            token: local_token(&env, name, &path)?,
        };
        assert_eq!(overlay.get(name), Some("file-value".into()));
        assert!(overlay.get("OTHER").is_none());
        env.insert(name.to_owned(), "exported".into());
        let overlay = TokenEnvironment {
            process: &env,
            name,
            token: local_token(&env, name, &path)?,
        };
        assert_eq!(overlay.get(name), Some("exported".into()));
        std::fs::write(&path, "SECRET=bad\nnot valid=private-value").unwrap();
        env.clear();
        let err = local_token(&env, name, &path).err().unwrap();
        assert!(!err.0.contains("private-value"));
        std::fs::remove_file(path).unwrap();
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod isolation_tests {
    use super::super::{IdentityPolicy, Launcher, Profile, Resolution, VerifiedCaller};
    use super::*;
    use std::collections::BTreeMap;
    const TOKEN: &str = "fixture-only-studio-token-value";
    fn definition() -> Result<ApplicationDefinition> {
        Ok(
            ApplicationDefinition::new("test", |_, _| panic!("unexpected startup")).with_identity(
                IdentityPolicy::new().with_demo_bearer(
                    VerifiedCaller::new("local")?,
                    SecretString::new("fixture-chat"),
                ),
            ),
        )
    }
    #[test]
    fn private_credentials_never_authorize_tcp_admin() -> Result<()> {
        let host = Launcher::new(definition()?.with_studio_socket("/unused/fixture.sock"))?;
        let Command::Api(api) = Command::parse(
            vec!["start-api".into()],
            host.definition.listen,
            &Default::default(),
        )?
        else {
            panic!()
        };
        let env = BTreeMap::from([("AGENT360_STUDIO_TOKEN".to_string(), TOKEN.to_string())]);
        let mut profile = Profile::default();
        host.api_profile(&api, &mut profile);
        let mut settings = Resolution::default();
        host.definition.catalog.resolve_fields(
            &profile,
            &env,
            &SettingOverrides::default(),
            &mut settings,
        );
        let api = host.base_api(&settings.finish()?, &api)?;
        let mut headers = crate::incoming::api::http::HeaderMap::new();
        headers.insert("authorization", format!("Bearer {TOKEN}").parse().unwrap());
        assert!(api.identity.studio_access(&headers).is_none());
        assert!(
            api.private_studio
                .unwrap()
                .1
                .studio_access(&headers)
                .is_some()
        );
        Ok(())
    }

    #[test]
    fn invalid_authority_stops_before_storage_or_launch() -> Result<()> {
        let env = BTreeMap::from([
            ("AGENT360_TOKEN".to_string(), TOKEN.to_string()),
            ("AGENT360_STUDIO_TOKEN".to_string(), TOKEN.to_string()),
        ]);
        let error = definition()?
            .run_with(vec!["start-api".into()], &env, SettingOverrides::default())
            .unwrap_err();
        assert!(error.0.contains("must differ") && !error.0.contains(TOKEN));
        let settings = DeveloperStudio {
            private_flag: "PRIVATE",
            state: Path::new("/unused"),
            socket: Path::new("/unused/test"),
            local_env: Path::new("/unused"),
            studio_link: "local",
            retrieval_hint: "test",
        };
        let scoped = definition()?.with_workspace(agent360_application::Workspace {
            project: "other".into(),
            ..Default::default()
        });
        let error = scoped
            .run_with_studio(
                vec!["start-api".into()],
                &BTreeMap::from([("PRIVATE".to_string(), "1".to_string())]),
                settings,
            )
            .unwrap_err();
        assert!(error.0.contains("standalone"));
        Ok(())
    }
}
