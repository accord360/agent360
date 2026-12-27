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
                "format"
                    if matches!(
                        value.as_str(),
                        Some(
                            "uint8"
                                | "uint16"
                                | "uint32"
                                | "uint64"
                                | "int8"
                                | "int16"
                                | "int32"
                                | "int64"
                                | "float"
                                | "double"
                        )
                    ) && matches!(
                        map.get("type").and_then(Value::as_str),
                        Some("integer" | "number")
                    ) => {}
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
    // JSON Schema treats format as an annotation. Enforce Rust integer bounds
    // before accepting a durable answer or committing an agent result.
    fn constrain(schema: &mut Value) {
        let Some(m) = schema.as_object_mut() else {
            return;
        };
        if let Some((min, max)) = match m.get("format").and_then(Value::as_str) {
            Some("uint8") => Some((0, u8::MAX as u64)),
            Some("uint16") => Some((0, u16::MAX as u64)),
            Some("uint32") => Some((0, u32::MAX as u64)),
            Some("uint64") => Some((0, u64::MAX)),
            Some("int8") => Some((i8::MIN as i64, i8::MAX as u64)),
            Some("int16") => Some((i16::MIN as i64, i16::MAX as u64)),
            Some("int32") => Some((i32::MIN as i64, i32::MAX as u64)),
            Some("int64") => Some((i64::MIN, i64::MAX as u64)),
            _ => None,
        } {
            m.insert(
                "allOf".into(),
                serde_json::json!([{"minimum":min,"maximum":max}]),
            );
        }
        if let Some(props) = m.get_mut("properties").and_then(Value::as_object_mut) {
            for sub in props.values_mut() {
                constrain(sub);
            }
        }
        for key in ["items", "additionalProperties"] {
            if let Some(sub) = m.get_mut(key) {
                constrain(sub);
            }
        }
    }
    let mut normalized = schema.clone();
    constrain(&mut normalized);
    jsonschema::validator_for(&normalized)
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
