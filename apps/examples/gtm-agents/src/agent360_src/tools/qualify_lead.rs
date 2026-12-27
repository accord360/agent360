use crate::agent360_src::settings::constants::QUALIFY_LEAD;
use agent360_sdk::JsonSchema;
use agent360_sdk::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, JsonSchema, PartialEq)]
#[schemars(crate = "agent360_sdk::schema")]
#[serde(deny_unknown_fields)]
pub(crate) struct LeadInput {
    pub(crate) company: String,
    #[schemars(range(min = 1))]
    pub(crate) seats: u32,
    pub(crate) monthly_budget_usd: u32,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
pub(crate) struct Qualification {
    pub(crate) company: String,
    pub(crate) estimated_monthly_usd: u64,
    pub(crate) qualified: bool,
    next_step: String,
}

/// Assess team size and budget using example seat pricing.
#[agent360_sdk::tool(name = QUALIFY_LEAD, effect = agent360_sdk::Effect::Pure)]
pub(crate) fn qualify_lead(lead: LeadInput) -> Result<Qualification> {
    if lead.company.trim().is_empty() || lead.seats == 0 {
        return Err(Error(
            "company and a positive seat count are required".into(),
        ));
    }
    // Example pricing only: USD 25 per seat monthly, with a 10-seat team minimum.
    let estimate = u64::from(lead.seats) * 25;
    let qualified = lead.seats >= 10 && u64::from(lead.monthly_budget_usd) >= estimate;
    Ok(Qualification {
        company: lead.company,
        estimated_monthly_usd: estimate,
        qualified,
        next_step: if qualified {
            "Prepare an internal demo agenda"
        } else {
            "Review team size and budget"
        }
        .into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_infers_input_and_output_schema_from_the_handler() {
        let (key, tool) = qualify_lead::register();
        let input = tool.definition().input_schema;
        assert_eq!(key, QUALIFY_LEAD);
        assert_eq!(input["properties"]["seats"]["minimum"], 1);
        assert_eq!(input["additionalProperties"], false);
        let output = tool.output_schema().unwrap();
        assert_eq!(output["properties"]["qualified"]["type"], "boolean");
    }
}
