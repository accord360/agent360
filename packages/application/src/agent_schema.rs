//! Local, bounded JSON Schema for the agent's text boundary. No resolvers or regex.
use agent360_core::{Error, Result};
use serde_json::Value;

pub(crate) fn compile(field: &str, schema: &Value) -> Result<jsonschema::Validator> {
    let invalid = |reason: &str| Error(format!("Agent schema {field}: {reason}"));
    if schema.to_string().len() > 16384 {
        return Err(invalid("maximum size is 16 KiB"));
    }
    if !schema.is_object() || schema.get("type").is_none() {
        return Err(invalid("expected an object with a type"));
    }
    fn check(v: &Value, depth: usize) -> std::result::Result<(), String> {
        if depth > 12 {
            return Err("maximum schema depth is 12".into());
        }
        if v.is_boolean() {
            return Ok(());
        }
        let map = v.as_object().ok_or("expected a schema object")?;
        for (key, value) in map {
            match key.as_str() {
                "properties" => {
                    for property in value
                        .as_object()
                        .ok_or("properties must be an object")?
                        .values()
                    {
                        check(property, depth + 1)?
                    }
                }
                "items" | "additionalProperties" => check(value, depth + 1)?,
                "type" | "title" | "description" | "required" | "enum" | "const" | "minimum"
                | "maximum" | "exclusiveMinimum" | "exclusiveMaximum" | "minLength"
                | "maxLength" | "minItems" | "maxItems" | "minProperties" | "maxProperties" => {}
                _ => return Err(format!("unsupported keyword {:.64}", key)),
            }
        }
        Ok(())
    }
    check(schema, 0).map_err(|e| invalid(&e))?;
    jsonschema::validator_for(schema)
        .map_err(|e| invalid(&format!("invalid constraint at {}", e.instance_path())))
}

pub(crate) fn validate(field: &str, schema: &Value, text: &str) -> Result<()> {
    if schema.is_null() {
        return Ok(());
    }
    let value = serde_json::from_str::<Value>(text)
        .map_err(|_| Error(format!("Agent schema {field}: expected a JSON value")))?;
    compile(field, schema)?.validate(&value).map_err(|e| {
        Error(format!(
            "Agent schema {field}: value at /{} violates {}",
            e.instance_path().to_string().trim_start_matches('/'),
            e.schema_path()
        ))
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn reject_remote_references_and_unsupported_constraints() {
        for schema in [
            json!({"type":"array","items":{"$ref":"file:///tmp/data"}}),
            json!({"type":"object","properties":{"id":{"$ref":"https://example.invalid"}}}),
            json!({"type":"number","maximum":"bad"}),
            json!({"type":"string","pattern":"."}),
        ] {
            assert!(compile("input", &schema).is_err());
        }
        assert!(validate("input", &Value::Null, "ordinary text").is_ok());
    }
}
