use agent360_sdk::{DataTable, JsonSchema};
use serde::{Deserialize, Serialize};

pub(crate) const ID: &str = "leads";

#[derive(JsonSchema, Serialize, Deserialize)]
#[schemars(crate = "agent360_sdk::schema")]
pub(crate) struct Lead {
    pub id: String,
    pub company: String,
    pub created_ms: u64,
    pub updated_ms: u64,
}

#[agent360_sdk::data_table(name=ID)]
pub(crate) fn leads() -> DataTable<Lead> {
    DataTable::new()
}
