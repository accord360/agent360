use agent360_sdk::prelude::*;

#[step(name = "format-total", isolated_test)]
pub fn format_total(value: u64) -> Result<String> {
    Ok(format!("Total {value}"))
}

#[test]
fn formats_zero() -> Result<()> {
    assert_eq!(format_total(0)?, "Total 0");
    Ok(())
}
