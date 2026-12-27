//! Typed startup settings. Discovery uses declarations without reading the environment.
use crate::{Error, Result};
use std::{
    any::Any,
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fmt,
    path::Path,
    sync::Arc,
};

type Value = Arc<dyn Any + Send + Sync>;
type Parser<T> = Arc<dyn Fn(&str) -> Option<T> + Send + Sync>;
type ErasedParser = Parser<Value>;
type Validator<T> = Arc<dyn Fn(&T) -> bool + Send + Sync>;
type Declare = Box<dyn Fn(&mut SettingsCatalog) -> Result<()>>;
type Build<T> = Box<dyn Fn(&ResolvedSettings) -> Result<T>>;

pub trait Environment {
    fn get(&self, name: &str) -> Option<OsString>;
}

pub struct ProcessEnvironment;

impl Environment for ProcessEnvironment {
    fn get(&self, name: &str) -> Option<OsString> {
        std::env::var_os(name)
    }
}

impl Environment for BTreeMap<String, String> {
    fn get(&self, name: &str) -> Option<OsString> {
        BTreeMap::get(self, name).map(OsString::from)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct SecretString(String);

impl SecretString {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

#[derive(Clone)]
pub struct EnvField<T> {
    name: String,
    description: String,
    hint: Option<&'static str>,
    parse: Parser<T>,
    validate_override: Validator<T>,
    default: Option<String>,
    secret: bool,
}

impl<T> EnvField<T> {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        parse: impl Fn(&str) -> Option<T> + Send + Sync + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            hint: None,
            parse: Arc::new(parse),
            validate_override: Arc::new(|_| true),
            default: None,
            secret: false,
        }
    }

    /// Public setup guidance for invalid or missing inputs. Never include
    /// credential material or the supplied value.
    pub fn with_hint(mut self, hint: &'static str) -> Self {
        self.hint = Some(hint);
        self
    }

    pub fn with_default(mut self, value: impl Into<String>) -> Self {
        self.default = Some(value.into());
        self
    }

    pub fn validate_override_with(
        mut self,
        validate: impl Fn(&T) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.validate_override = Arc::new(validate);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

impl EnvField<SecretString> {
    /// The validator may check token syntax. Errors and templates never include the value.
    pub fn secret(
        name: impl Into<String>,
        description: impl Into<String>,
        valid: impl Fn(&str) -> bool + Send + Sync + 'static,
    ) -> Self {
        let valid = Arc::new(valid);
        let validator = valid.clone();
        let mut field = Self::new(name, description, move |text| {
            valid(text).then(|| SecretString::new(text))
        })
        .validate_override_with(move |value| validator(value.expose()));
        field.secret = true;
        field
    }
}

#[derive(Default)]
pub struct Profile(BTreeSet<String>);

impl Profile {
    pub fn enable(&mut self, feature: impl Into<String>) {
        self.0.insert(feature.into());
    }

    pub fn includes(&self, feature: &str) -> bool {
        self.0.contains(feature)
    }
}

/// An unconditional or named-profile requirement. A conditional field can
/// be useful in one mode and mandatory in another.
#[derive(Clone)]
pub enum Requirement {
    Required,
    Optional,
    When {
        active: Vec<String>,
        required: Vec<String>,
        condition: String,
    },
}

impl Requirement {
    fn active(&self, profile: &Profile) -> bool {
        match self {
            Self::When {
                active, required, ..
            } => active
                .iter()
                .chain(required)
                .any(|flag| profile.includes(flag)),
            _ => true,
        }
    }

    fn required(&self, profile: &Profile) -> bool {
        match self {
            Self::When { required, .. } => required.iter().any(|flag| profile.includes(flag)),
            Self::Required => true,
            Self::Optional => false,
        }
    }

    fn describe(&self) -> &str {
        match self {
            Self::When { condition, .. } => condition,
            Self::Required => "Required.",
            Self::Optional => "Optional.",
        }
    }
}

#[derive(Clone)]
struct Declaration {
    owner: String,
    description: String,
    hint: Option<&'static str>,
    kind: &'static str,
    default: Option<String>,
    secret: bool,
    selector: bool,
    requirement: Requirement,
    parse: ErasedParser,
    valid_override: Arc<dyn Fn(&Value) -> bool + Send + Sync>,
}

#[derive(Clone, Default)]
pub struct SettingsCatalog {
    fields: BTreeMap<String, Declaration>,
}

impl SettingsCatalog {
    pub fn declare<T: Send + Sync + 'static>(
        &mut self,
        owner: &str,
        field: &EnvField<T>,
        requirement: Requirement,
    ) -> Result<()> {
        self.insert(owner, field, requirement, false)
    }

    pub fn selector<T: Send + Sync + 'static>(
        &mut self,
        owner: &str,
        field: &EnvField<T>,
        requirement: Requirement,
    ) -> Result<()> {
        self.insert(owner, field, requirement, true)
    }

    fn insert<T: Send + Sync + 'static>(
        &mut self,
        owner: &str,
        field: &EnvField<T>,
        requirement: Requirement,
        selector: bool,
    ) -> Result<()> {
        let name = field.name();
        if name.is_empty()
            || !name.as_bytes()[0].is_ascii_uppercase()
            || !name
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(Error(format!(
                "invalid environment variable name declared by {owner}"
            )));
        }
        if let Some(existing) = self.fields.get(name) {
            return Err(Error(format!(
                "{name} is declared by both {} and {owner}",
                existing.owner
            )));
        }
        if let Some(default) = &field.default
            && (field.secret || !safe_default(default) || (field.parse)(default).is_none())
        {
            return Err(Error(format!("{owner} {name}: invalid or unsafe default")));
        }
        let parse = Arc::clone(&field.parse);
        let validate = Arc::clone(&field.validate_override);
        self.fields.insert(
            name.into(),
            Declaration {
                owner: owner.into(),
                description: field.description.clone(),
                hint: field.hint,
                kind: std::any::type_name::<T>(),
                default: field.default.clone(),
                secret: field.secret,
                selector,
                requirement,
                parse: Arc::new(move |text| parse(text).map(|value| Arc::new(value) as Value)),
                valid_override: Arc::new(move |value| {
                    value
                        .downcast_ref::<T>()
                        .is_some_and(|value| validate(value))
                }),
            },
        );
        Ok(())
    }

    pub fn resolve_selectors(
        &self,
        profile: &Profile,
        environment: &dyn Environment,
        overrides: &SettingOverrides,
        resolution: &mut Resolution,
    ) {
        self.resolve_phase(true, profile, environment, overrides, resolution);
    }

    pub fn resolve_fields(
        &self,
        profile: &Profile,
        environment: &dyn Environment,
        overrides: &SettingOverrides,
        resolution: &mut Resolution,
    ) {
        self.resolve_phase(false, profile, environment, overrides, resolution);
    }

    fn resolve_phase(
        &self,
        selectors: bool,
        profile: &Profile,
        environment: &dyn Environment,
        overrides: &SettingOverrides,
        resolution: &mut Resolution,
    ) {
        for (name, field) in &self.fields {
            if field.selector != selectors || !field.requirement.active(profile) {
                continue;
            }
            let result = resolve_field(name, field, environment, overrides);
            let reason = match result {
                Ok(Some(value)) => {
                    resolution.values.0.insert(name.clone(), value);
                    continue;
                }
                Ok(None) if !field.requirement.required(profile) => continue,
                Ok(None) => "required value is missing",
                Err(reason) => reason,
            };
            if let Some(hint) = field.hint {
                resolution.problem(&field.owner, name, format!("{reason}. {hint}"));
            } else {
                resolution.problem(&field.owner, name, reason);
            }
        }
    }

    pub fn discover(&self, profile: &Profile) -> String {
        let mut output = String::new();
        for (name, field) in &self.fields {
            if field.requirement.active(profile) {
                let status = if field.requirement.required(profile) {
                    "required"
                } else {
                    "optional"
                };
                let kind = if field.secret { "secret" } else { field.kind };
                output.push_str(&format!(
                    "{name}\t{}\t{status}\t{kind}\t{}\n",
                    field.owner,
                    field.requirement.describe()
                ));
            }
        }
        output
    }

    pub fn render_template(&self) -> String {
        let mut output = format!("{TEMPLATE_START}\n");
        let groups: BTreeSet<_> = self.fields.values().map(|field| &field.owner).collect();
        for owner in groups {
            output.push_str(&format!("\n# {}\n", one_line(owner)));
            for (name, field) in &self.fields {
                if &field.owner == owner {
                    let description = one_line(&field.description);
                    let condition = one_line(field.requirement.describe());
                    let sample = field.default.as_deref().unwrap_or("");
                    output.push_str(&format!("# {description} {condition}\n# {name}={sample}\n"));
                }
            }
        }
        output.push_str(&format!("{TEMPLATE_END}\n"));
        output
    }
}

fn resolve_field(
    name: &str,
    field: &Declaration,
    environment: &dyn Environment,
    overrides: &SettingOverrides,
) -> std::result::Result<Option<Value>, &'static str> {
    if let Some(value) = overrides.0.get(name) {
        return (field.valid_override)(value)
            .then(|| Some(Arc::clone(value)))
            .ok_or("typed override is invalid or has the wrong type");
    }
    let input = environment
        .get(name)
        .map(|value| value.into_string().map_err(|_| "value is not UTF-8"))
        .transpose()?;
    match input
        .as_deref()
        .filter(|text| !text.trim().is_empty())
        .or(field.default.as_deref())
    {
        Some(text) => (field.parse)(text)
            .map(Some)
            .ok_or("value has an invalid format"),
        None => Ok(None),
    }
}

#[derive(Default)]
pub struct SettingOverrides(BTreeMap<String, Value>);

impl SettingOverrides {
    pub fn set<T: Send + Sync + 'static>(&mut self, field: &EnvField<T>, value: T) {
        self.0.insert(field.name.clone(), Arc::new(value));
    }
}

#[derive(Default)]
pub struct ResolvedSettings(BTreeMap<String, Value>);

impl ResolvedSettings {
    pub fn get<T: Send + Sync + 'static>(&self, field: &EnvField<T>) -> Option<&T> {
        self.0
            .get(field.name())
            .and_then(|value| value.downcast_ref())
    }
    pub fn require<T: Send + Sync + 'static>(&self, field: &EnvField<T>) -> Result<&T> {
        self.get(field)
            .ok_or_else(|| Error(format!("{} was not resolved", field.name())))
    }
}

/// A typed settings projection paired with a constructor. The caller declares
/// the component before preflight and builds it from validated settings.
pub struct Configured<T> {
    declare: Declare,
    build: Build<T>,
}

impl<T> Configured<T> {
    pub fn new<S: 'static>(
        declare: impl Fn(&mut SettingsCatalog) -> Result<()> + 'static,
        project: impl Fn(&ResolvedSettings) -> Result<S> + 'static,
        build: impl Fn(S) -> Result<T> + 'static,
    ) -> Self {
        Self {
            declare: Box::new(declare),
            build: Box::new(move |settings| build(project(settings)?)),
        }
    }

    pub fn declare(&self, catalog: &mut SettingsCatalog) -> Result<()> {
        (self.declare)(catalog)
    }

    pub fn build(&self, settings: &ResolvedSettings) -> Result<T> {
        (self.build)(settings)
    }
}

#[derive(Default)]
pub struct Resolution {
    values: ResolvedSettings,
    problems: BTreeSet<(String, String, String)>,
}

impl Resolution {
    pub fn settings(&self) -> &ResolvedSettings {
        &self.values
    }

    pub fn failed(&self, field: &str) -> bool {
        self.problems.iter().any(|(_, name, _)| name == field)
    }

    pub fn problem(&mut self, owner: &str, field: &str, reason: impl Into<String>) {
        self.problems
            .insert((owner.into(), field.into(), reason.into()));
    }

    pub fn finish(self) -> Result<ResolvedSettings> {
        if self.problems.is_empty() {
            return Ok(self.values);
        }
        let mut message = "invalid startup settings".to_owned();
        for (owner, field, reason) in self.problems {
            message.push_str(&format!("\n- {owner} {field}: {reason}"));
        }
        Err(Error(message))
    }
}

const TEMPLATE_START: &str = "# BEGIN Agent360 generated settings";
const TEMPLATE_END: &str = "# END Agent360 generated settings";

fn one_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn safe_default(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_./:@+-".contains(&b))
}

/// Merge one generated block and preserve content outside it.
pub fn merge_template(existing: &str, generated: &str) -> Result<String> {
    let mut offset = 0;
    let mut start = None;
    let mut end = None;
    for line in existing.split_inclusive('\n') {
        match line.trim_end_matches(['\r', '\n']) {
            TEMPLATE_START if start.is_none() && end.is_none() => start = Some(offset),
            TEMPLATE_END if start.is_some() && end.is_none() => end = Some(offset + line.len()),
            TEMPLATE_START | TEMPLATE_END => {
                return Err(Error("invalid generated template markers".into()));
            }
            _ => {}
        }
        offset += line.len();
    }
    match (start, end) {
        (Some(start), Some(end)) => Ok(format!(
            "{}{generated}{}",
            &existing[..start],
            &existing[end..]
        )),
        (None, None) if existing.is_empty() || existing.ends_with('\n') => {
            Ok(format!("{existing}{generated}"))
        }
        (None, None) => Ok(format!("{existing}\n{generated}")),
        _ => Err(Error("unclosed generated template block".into())),
    }
}

/// Check or update the explicitly named example template.
pub fn manage_template(path: &Path, generated: &str, check: bool) -> Result<()> {
    if path.file_name().and_then(|name| name.to_str()) != Some(".env.example") {
        return Err(Error("choose a .env.example template path".into()));
    }
    let existing = match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => std::fs::read_to_string(path)
            .map_err(|_| Error("cannot read example template".into()))?,
        Ok(_) => return Err(Error("example template must be a regular file".into())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return Err(Error("cannot inspect example template".into())),
    };
    let updated = merge_template(&existing, generated)?;
    if existing == updated {
        return Ok(());
    }
    if check {
        return Err(Error("generated example template is out of date".into()));
    }
    std::fs::write(path, updated).map_err(|_| Error("cannot write example template".into()))
}
