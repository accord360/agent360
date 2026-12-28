#[allow(unused_imports)]
use super::tools::double as _;
use super::{
    agents::{analyst::analyst, reader::reader},
    model_profiles::offline::offline,
    observability::local::local,
    steps::format_total::format_total,
    workflows::receipt::receipt,
};
use agent360_sdk::{Project, Result};

pub fn project() -> Result<Project> {
    agent360_sdk::project! { "starter";
        observability(local);
        model_profile(offline);
        step(agent360_sdk::builtins::START);
        step(agent360_sdk::builtins::END);
        step(format_total);
        workflow(receipt);
        agent(analyst);
        agent(reader);
    }
    .build()
}
