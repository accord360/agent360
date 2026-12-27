use agent360_sdk::{Error, Result};

/// Format a bounded internal draft without sending it.
#[agent360_sdk::step(name = "internal-draft", isolated_test)]
pub(crate) fn internal_draft(body: String) -> Result<String> {
    if body.trim().is_empty() || body.len() > 8192 {
        return Err(Error("expected nonempty draft text".into()));
    }
    Ok(format!("Internal draft · {body}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draft_boundary() -> Result<()> {
        for input in [
            String::new(),
            "  ".into(),
            "x".repeat(8193),
            "é".repeat(4097),
        ] {
            assert!(internal_draft(input).is_err());
        }
        for input in ["x".repeat(8192), "é".repeat(4096), "  Review  ".into()] {
            assert_eq!(
                internal_draft(input.clone())?,
                format!("Internal draft · {input}")
            );
        }
        Ok(())
    }
}
