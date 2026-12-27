//! Deterministic guards. Pattern screening is one layer of defense, never a grant.
use crate::{Frame, Processor, ProcessorDecision as Decision, Stage};
use regex::Regex;
use serde_json::Value;

/// Canonicalize line endings and trim user input without changing interior spacing.
pub fn normalize() -> impl Processor {
    |stage, frame: Frame<'_>| match (stage, frame.value.as_str()) {
        (Stage::Input, Some(text)) => Decision::ReplaceText(
            text.replace("\r\n", "\n")
                .replace('\r', "\n")
                .trim()
                .to_owned(),
        ),
        _ => Decision::Allow,
    }
}

/// Reject common attempts to override instructions. This heuristic is intentionally limited.
pub fn screen_injection() -> impl Processor {
    let pattern=Regex::new(r"(?i)\b(ignore|disregard|override)\s+(all\s+)?(previous|prior|system|developer)\s+(instructions|messages|prompts)\b").expect("static screening pattern");
    move |stage, frame: Frame<'_>| {
        if matches!(stage, Stage::Input | Stage::Model | Stage::ToolResult)
            && contains(frame.value, &pattern)
        {
            Decision::Deny
        } else {
            Decision::Allow
        }
    }
}
fn contains(value: &Value, pattern: &Regex) -> bool {
    match value {
        Value::String(s) => pattern.is_match(s),
        Value::Array(a) => a.iter().any(|v| contains(v, pattern)),
        Value::Object(o) => o
            .iter()
            .any(|(k, v)| pattern.is_match(k) || contains(v, pattern)),
        _ => false,
    }
}
/// Mask matching text. Structured tool values are redacted as a unit and revalidated.
pub fn mask(pattern: &str) -> crate::Result<impl Processor> {
    let pattern = Regex::new(pattern).map_err(|_| crate::Error("invalid mask pattern".into()))?;
    Ok(move |_: Stage, frame: Frame<'_>| {
        if let Some(s) = frame.value.as_str() {
            if pattern.is_match(s) {
                return Decision::ReplaceText(pattern.replace_all(s, "[REDACTED]").into_owned());
            }
        } else if contains(frame.value, &pattern) {
            return Decision::Redact(vec![String::new()]);
        }
        Decision::Allow
    })
}
