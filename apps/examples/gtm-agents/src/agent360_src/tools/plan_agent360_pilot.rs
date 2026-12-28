use agent360_sdk::{JsonSchema, Result};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
#[serde(rename_all = "snake_case")]
pub(crate) enum Goal {
    RecoverWorkflow,
    HumanApproval,
    InspectRuns,
    SlackIntake,
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
#[serde(rename_all = "snake_case")]
pub(crate) enum RustReadiness {
    Available,
    OpenToPilot,
    Unknown,
    Excluded,
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
#[serde(deny_unknown_fields)]
pub(crate) struct PilotInput {
    /// The engineering problem the buyer wants to test.
    goal: Goal,
    /// Use unknown unless the team has stated whether it can run Rust.
    rust_readiness: RustReadiness,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
pub(crate) struct PilotPlan {
    fit: String,
    prerequisite: String,
    experiment: Option<String>,
    pass_if: Option<String>,
}

/// Evaluate Agent360 fit and design a measurable pilot for one engineering workflow.
#[agent360_sdk::tool(name = "plan_agent360_pilot", effect = agent360_sdk::Effect::Pure)]
pub(crate) fn plan_agent360_pilot(input: PilotInput) -> Result<PilotPlan> {
    use RustReadiness::*;
    let (fit, prerequisite) = match input.rust_readiness {
        Excluded => {
            return Ok(PilotPlan {
                fit: "blocked".into(),
                prerequisite:
                    "Agent360 is Rust-first. Revisit if an isolated Rust service becomes an option."
                        .into(),
                experiment: None,
                pass_if: None,
            });
        }
        Unknown => (
            "discovery",
            "Check whether one engineer can evaluate the Rust SDK in isolation.",
        ),
        OpenToPilot => (
            "explore",
            "Identify an engineer to try the Rust SDK on synthetic inputs outside production.",
        ),
        Available => (
            "pilot",
            "Choose one representative workflow and record its current behavior on synthetic inputs.",
        ),
    };
    let (experiment, pass_if) = match input.goal {
        Goal::RecoverWorkflow => (
            "Checkpoint a completed step, fail the next step once, then resume the same run. Use a counter for the first step.",
            "The run reaches END, the failed step succeeds on retry, and the first step's counter stays at one.",
        ),
        Goal::HumanApproval => (
            "Put an approval before a simulated external write. Run once with rejection and once with approval.",
            "The write count stays at zero while pending and after rejection, and reaches one after approval.",
        ),
        Goal::InspectRuns => (
            "Run two synthetic cases through opposite branches. Introduce a known failure in one branch and inspect both runs in Studio.",
            "An engineer can identify the failed step and the skipped branch in each applicable run without reading server logs.",
        ),
        Goal::SlackIntake => (
            "Use a sandbox Slack app and a linked test member. Send one synthetic request and a follow-up in its thread, then start a separate thread.",
            "The follow-up uses the original context, the separate thread does not inherit it, and all three turns have inspectable runs.",
        ),
    };
    Ok(PilotPlan {
        fit: fit.into(),
        prerequisite: prerequisite.into(),
        experiment: Some(experiment.into()),
        pass_if: Some(pass_if.into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_constraint_blocks_a_pilot_without_disqualifying_an_unknown_stack() -> Result<()> {
        let plan = |rust_readiness| {
            plan_agent360_pilot(PilotInput {
                goal: Goal::RecoverWorkflow,
                rust_readiness,
            })
        };
        let blocked = plan(RustReadiness::Excluded)?;
        assert_eq!(blocked.fit, "blocked");
        assert!(blocked.experiment.is_none() && blocked.pass_if.is_none());
        let unknown = plan(RustReadiness::Unknown)?;
        assert_eq!(unknown.fit, "discovery");
        assert!(unknown.prerequisite.contains("Rust"));
        assert!(unknown.pass_if.unwrap().contains("counter"));
        Ok(())
    }

    #[test]
    fn only_categorical_inputs_are_accepted() {
        for raw in [
            serde_json::json!({"goal":"discount","rust_readiness":"unknown"}),
            serde_json::json!({"goal":"slack_intake","rust_readiness":"available","company":"Example"}),
        ] {
            assert!(serde_json::from_value::<PilotInput>(raw).is_err());
        }
    }
}
