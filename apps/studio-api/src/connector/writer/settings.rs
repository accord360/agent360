//! Only replace literals in the registered SDK builder. Never accept a path,
//! arbitrary source text or a model outside the agent's approved alternatives.
use super::*;
use std::ops::Range;
use syn::{Expr, Lit, Stmt, spanned::Spanned};

struct Builder {
    name: String,
    name_span: Range<usize>,
    primary: String,
    alternatives: Vec<String>,
    preference: Option<(String, Range<usize>)>,
    insert: usize,
    shared_limits: bool,
}
fn literal(expr: &Expr) -> Result<String> {
    if let Expr::Lit(l) = expr
        && let Lit::Str(s) = &l.lit
    {
        return Ok(s.value());
    }
    Err(DENIED)
}
fn span(expr: &Expr) -> Range<usize> {
    let span: proc_macro2::Span = expr.span();
    span.byte_range()
}

impl Builder {
    fn parse(text: &str, id: &str) -> Result<Self> {
        let file = syn::parse_file(text).map_err(|_| DENIED)?;
        let mut agents = file.items.iter().filter_map(|item| {
            let syn::Item::Fn(f) = item else { return None };
            f.attrs
                .iter()
                .any(|a| a.path().segments.last().is_some_and(|s| s.ident == "agent"))
                .then_some(f)
        });
        let f = agents.next().ok_or(DENIED)?;
        require(agents.next().is_none() && f.sig.ident == id.replace('-', "_"))?;
        // The SDK templates return the builder directly, wrap it in Ok, or
        // assign it to a local before feature-specific attachments.
        let mut expr = match f.block.stmts.first() {
            Some(Stmt::Local(local)) => &*local.init.as_ref().ok_or(DENIED)?.expr,
            Some(Stmt::Expr(expr, None)) => expr,
            _ => return Err(DENIED),
        };
        if let Expr::Call(call) = expr
            && matches!(&*call.func, Expr::Path(p) if p.path.is_ident("Ok"))
        {
            expr = call.args.first().ok_or(DENIED)?;
        }
        let mut primary = None;
        let mut alternatives = Vec::new();
        let mut preference = None;
        let mut insert = 0;
        let mut shared_limits = false;
        while let Expr::MethodCall(m) = expr {
            match m.method.to_string().as_str() {
                "model_profile" | "approve_profile" | "prefer_profile" => {
                    require(m.args.len() == 1)?;
                    let arg = &m.args[0];
                    let value = literal(arg)?;
                    if m.method == "approve_profile" {
                        alternatives.push(value);
                    } else if m.method == "prefer_profile" {
                        require(preference.replace((value, span(arg))).is_none())?;
                    } else {
                        require(primary.replace(value).is_none())?;
                        insert = m.paren_token.span.close().byte_range().end;
                    }
                }
                "settings" => shared_limits = true,
                _ => {}
            }
            expr = &m.receiver;
        }
        let Expr::Call(new) = expr else {
            return Err(DENIED);
        };
        require(
            matches!(&*new.func, Expr::Path(p) if p.path.segments.len()==2 && p.path.segments[0].ident=="LlmAgent" && p.path.segments[1].ident=="new")
                && new.args.len() == 1,
        )?;
        let name = &new.args[0];
        let primary = primary.ok_or(DENIED)?;
        Ok(Self {
            name: literal(name)?,
            name_span: span(name),
            primary,
            alternatives,
            preference,
            insert,
            shared_limits,
        })
    }
    fn model(&self) -> &str {
        self.preference.as_ref().map_or(&self.primary, |(v, _)| v)
    }
    fn render(&self, text: &str, name: &str, model: &str) -> Result<String> {
        let mut next = text.to_owned();
        if model != self.model() {
            require(model == self.primary || self.alternatives.iter().any(|a| a == model))?;
            if let Some((_, range)) = &self.preference {
                next.replace_range(range.clone(), &format!("{model:?}"));
            } else {
                let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
                next.insert_str(
                    self.insert,
                    &format!("{eol}        .prefer_profile({model:?})"),
                );
            }
        }
        if name != self.name {
            next.replace_range(self.name_span.clone(), &format!("{name:?}"));
        }
        Ok(next)
    }
}

const DEFAULTS: &str = "configuration/defaults";
const LIMITS: &str = "settings/limits";

fn modified(file: &Value, next: String) -> Result<Value> {
    safe(&next)?;
    let mut change = file.clone();
    change["next"] = json!(next);
    change["kind"] = json!("modified");
    Ok(change)
}
fn json_change(file: &Value, data: &Value) -> Result<Value> {
    let before = field(file, "text")?;
    let mut text = serde_json::to_string_pretty(data).map_err(|_| INVALID)?;
    if before.ends_with('\n') {
        text.push('\n');
    }
    if before.contains("\r\n") {
        text = text.replace('\n', "\r\n");
    }
    modified(file, text)
}

impl Writer {
    fn verified_file(&self, entries: &Value, key: &str, writer: &str) -> Result<Value> {
        let d = &entries[key];
        let f = &d["files"][0];
        require(
            d["writer"] == writer
                && d["read_only"].is_null()
                && f["owners"]
                    .as_array()
                    .is_some_and(|owners| owners.contains(&json!(key))),
        )?;
        let file = self.source_file(
            &format!("{}{}", self.prefix(), field(f, "path")?),
            &f["owners"],
        )?;
        if digest(field(&file, "text")?) != f["digest"] {
            return Err(STALE);
        }
        Ok(file)
    }

    // Resolve the same trusted source for status, review and apply.
    pub(super) fn agent_settings(
        &self,
        entries: &Value,
        key: &str,
        request: Option<&Value>,
    ) -> Result<(Value, Vec<Value>)> {
        let id = key.strip_prefix("agent/").ok_or(INVALID)?;
        let agent = &entries[key];
        require(
            agent["registered"] == true
                && agent["files"][0]["path"]
                    == format!("src/agent360_src/agents/{}.rs", id.replace('-', "_")),
        )?;
        let file = self.verified_file(entries, key, "rust")?;
        let text = field(&file, "text")?;
        let builder = Builder::parse(text, id)?;
        let model_key = format!("model/{id}");
        let eligible = &entries[&model_key]["schema"]["profiles"]["eligible"];
        let mut current = json!({"name":builder.name});
        let mut overrides = None;
        let rules = &entries[DEFAULTS]["schema"]["properties"][key];
        if rules["default"].is_object()
            && agent["files"].as_array().is_some_and(|files| {
                files
                    .iter()
                    .any(|f| f["path"] == entries[DEFAULTS]["files"][0]["path"])
            })
        {
            let defaults = self.verified_file(entries, DEFAULTS, "settings")?;
            let all: Value = serde_json::from_str(field(&defaults, "text")?).map_err(|_| STALE)?;
            require(all.is_object() && all.get(&model_key).is_none())?;
            current = all.get(key).unwrap_or(&rules["default"]).clone();
            valid_fields(&agent["schema"], &current)?;
            overrides = Some((defaults, all));
        }
        let limit_rule = &entries[LIMITS]["schema"]["properties"][id];
        let limits = builder.shared_limits
            && overrides.is_some()
            && agent["dependencies"]
                .as_array()
                .is_some_and(|deps| deps.contains(&json!(LIMITS)))
            && limit_rule["type"] == "integer"
            && limit_rule["minimum"].as_u64().is_some_and(|n| n > 0)
            && limit_rule["maximum"].is_u64();
        let model = builder.model();
        let metadata =
            json!({"values":current,"model":model,"limits":limits.then_some(limit_rule)});
        let Some(config) = request else {
            return Ok((metadata, vec![]));
        };
        require(
            config
                .as_object()
                .is_some_and(|o| o.len() == 3 && o.contains_key("base")),
        )?;
        let values = &config["values"];
        let chosen = field(config, "model")?;
        let name = field(values, "name")?;
        require(
            !name.trim().is_empty()
                && name.trim() == name
                && name.len() <= 128
                && !name.chars().any(char::is_control),
        )?;
        if chosen != model {
            require(
                eligible
                    .as_array()
                    .is_some_and(|ps| ps.iter().any(|p| p["key"] == chosen))
                    && entries[format!("model-choice/{chosen}")].is_object(),
            )?;
        }
        let mut diff = Vec::new();
        let next = builder.render(
            text,
            if current["name"] == name {
                &builder.name
            } else {
                name
            },
            chosen,
        )?;
        if next != text {
            let check = Builder::parse(&next, id)?;
            require(check.model() == chosen && (current["name"] == name || check.name == name))?;
            diff.push(modified(&file, next)?);
        }
        if let Some((defaults, mut all)) = overrides {
            // A runtime override can only lower the compiled limit. A source
            // edit also updates the backing file, so use its declared range.
            let mut schema = agent["schema"].clone();
            if limits {
                schema["properties"]["max_model_calls"] = limit_rule.clone();
            }
            valid_fields(&schema, values)?;
            for key in ["input_schema", "output_schema"] {
                if !values[key].is_null() {
                    agent360_sdk::sources::check_generation_schema(&values[key])
                        .map_err(|_| Code::UNPROCESSABLE_ENTITY)?;
                }
            }
            if current["max_model_calls"] != values["max_model_calls"] {
                require(limits)?;
                let limit_file = self.verified_file(entries, LIMITS, "json")?;
                let mut calls: Value =
                    serde_json::from_str(field(&limit_file, "text")?).map_err(|_| STALE)?;
                require(calls.get(id).is_some())?;
                if calls[id] != values["max_model_calls"] {
                    calls[id] = values["max_model_calls"].clone();
                    valid_fields(&entries[LIMITS]["schema"], &calls)?;
                    diff.push(json_change(&limit_file, &calls)?);
                }
            }
            let extra = ["internal", "input_schema", "output_schema"]
                .iter()
                .any(|k| values[*k] != current[*k]);
            if values != &current && (extra || all.get(key).is_some()) {
                all[key] = values.clone();
                let change = json_change(&defaults, &all)?;
                let mut scoped = json!({ "configuration/defaults": entries[DEFAULTS] });
                if limits {
                    scoped[DEFAULTS]["schema"]["properties"][key]["schema"]["properties"]["max_model_calls"] =
                        limit_rule.clone();
                }
                validate(&scoped, DEFAULTS, &defaults, field(&change, "next")?)?;
                diff.push(change);
            }
        } else {
            require(values == &json!({"name":name}))?;
        }
        require(!diff.is_empty())?;
        Ok((metadata, diff))
    }
}
