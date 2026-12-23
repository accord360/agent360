mod follow_up;
pub(crate) mod gtm;
pub(crate) mod hr;
mod lead_intake;
pub(crate) use gtm::GtmFixture;
pub(crate) use hr::HrFixture;
pub(crate) use lead_intake::GroundedGtmProvider;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Defaults {
    pub gtm: usize,
    pub hr: usize,
}
pub(crate) fn defaults() -> agent360_sdk::Result<Defaults> {
    let values: Defaults = serde_json::from_str(include_str!("defaults.json"))
        .map_err(|_| agent360_sdk::Error("invalid agent defaults".into()))?;
    if !(1..=8).contains(&values.gtm) || !(1..=8).contains(&values.hr) {
        return Err(agent360_sdk::Error(
            "agent call limits must be within 1..=8".into(),
        ));
    }
    Ok(values)
}
