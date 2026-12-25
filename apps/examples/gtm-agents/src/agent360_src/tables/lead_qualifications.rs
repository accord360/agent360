use super::leads;
use agent360_sdk::{JsonSchema, ProjectTable};

pub(crate) const ID: &str = "lead_qualifications";

#[derive(JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
pub(crate) struct Assessment {
    pub lead_id: String,
    pub operation_id: String,
    pub qualified: bool,
    pub estimated_monthly_usd: u64,
}

pub(crate) fn table() -> ProjectTable<Assessment> {
    ProjectTable::new(ID).belongs_to::<leads::Lead>(leads::ID)
}
