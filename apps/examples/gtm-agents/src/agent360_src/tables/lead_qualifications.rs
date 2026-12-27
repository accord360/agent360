use super::leads;
use agent360_sdk::{DataTable, JsonSchema};

pub(crate) const ID: &str = "lead_qualifications";

#[derive(JsonSchema, serde::Serialize, serde::Deserialize)]
#[schemars(crate = "agent360_sdk::schema")]
pub(crate) struct Assessment {
    pub id: String,
    pub seats: u32,
    pub monthly_budget_usd: u32,
    pub next_step: String,
    pub run_id: String,
    pub definition_revision: u32,
    pub created_ms: u64,
    pub lead_id: String,
    pub operation_id: String,
    pub qualified: bool,
    pub estimated_monthly_usd: u64,
}

#[agent360_sdk::data_table(name=ID)]
pub(crate) fn lead_qualifications() -> DataTable<Assessment> {
    DataTable::new().belongs_to::<leads::Lead>(leads::ID)
}

impl agent360_sdk::project::Related<leads::Lead> for Assessment {
    fn references(&self, lead: &leads::Lead, operation: &str) -> bool {
        self.lead_id == lead.id
            && self.operation_id == operation
            && !lead.id.is_empty()
            && !self.id.is_empty()
            && !self.run_id.is_empty()
            && self.seats > 0
            && !lead.company.trim().is_empty()
            && self.definition_revision == 1
    }
}
