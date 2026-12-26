use super::{
    agents::{analyst::analyst, reader::reader},
    model_profiles::offline::offline,
    observability::local::local,
    steps::format_total::format_total,
    tools::double::double,
    workflows::receipt::receipt,
};
use agent360_sdk::{Project, Result};

pub fn project() -> Result<Project> {
    agent360_sdk::project! { "starter";
        observability(local);
        model_profile(offline);
        step(format_total);
        workflow(receipt);
        tool(double);
        agent(analyst);
        agent(reader);
    }
    .build()
}
