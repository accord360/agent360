use agent360_sdk::{JsonSchema, ProjectTable};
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

pub(crate) fn table() -> ProjectTable<Lead> {
    ProjectTable::new(ID)
}
