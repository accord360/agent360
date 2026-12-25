use crate::agent360_src::tools::LeadInput;
use agent360_sdk::{JsonSchema, ProjectTable};

pub(crate) const ID: &str = "leads";

#[derive(JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
pub(crate) struct Lead {
    pub id: String,
    pub input: LeadInput,
}

pub(crate) fn table() -> ProjectTable<Lead> {
    ProjectTable::new(ID)
}
