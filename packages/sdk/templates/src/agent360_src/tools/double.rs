/// Double an unsigned integer.
#[agent360_sdk::tool(args)]
pub fn double(value: u32) -> u64 {
    u64::from(value) * 2
}

#[test]
fn returns_double() {
    assert_eq!(double(21), 42);
}
