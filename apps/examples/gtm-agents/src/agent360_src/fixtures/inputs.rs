pub(crate) fn examples() -> std::collections::BTreeMap<String, serde_json::Value> {
    [
        (
            "workflow/capacity-plan",
            serde_json::json!({"scheduled_at":32400}),
        ),
        (
            "workflow/lead-audit",
            serde_json::json!([{"company":"Demo","seats":12},{"seats":0}]),
        ),
        ("agent/gtm", serde_json::json!("Our Rust team has to restart failed workflows from scratch. How would we pilot Agent360?")),
        (
            "tool/plan_agent360_pilot",
            serde_json::json!({"goal":"recover_workflow","rust_readiness":"available"}),
        ),
        ("agent/hr", serde_json::json!("How do I request leave?")),
        (
            "workflow/demo-follow-up",
            serde_json::json!("Prepare a product evaluation"),
        ),
        (
            "tool/qualify_lead",
            serde_json::json!({"company":"Demo","seats":12,"monthly_budget_usd":600}),
        ),
        (
            "model/gtm",
            serde_json::json!("Describe a sales demo in one sentence."),
        ),
        (
            "model/hr",
            serde_json::json!("Describe a leave request in one sentence."),
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v))
    .collect()
}

/// Inert, synthetic diagnostic for the Studio comparison walkthrough.
pub(crate) fn qualification() -> agent360_sdk::playground::Scenario {
    agent360_sdk::playground::Scenario {
        first: "Qualify Northwind Demo for 12 seats at USD 600 monthly.".into(),
        follow_up: "What is the next step?".into(),
        instruction: "Reuse the verified seat count".into(),
        tool: crate::agent360_src::settings::constants::QUALIFY_LEAD.into(),
        arguments: serde_json::json!({"company":"Northwind Demo","seats":12,"monthly_budget_usd":600}),
        result: serde_json::json!({"company":"Northwind Demo","seats":12,"monthly_budget_usd":600,"qualified":true}),
        initial: "Northwind Demo qualifies in this fixture. 12 seats · USD 600 monthly.".into(),
        regression: "How many seats do you need?".into(),
        correction: "Using the verified 12 seats, prepare an internal demo agenda.".into(),
    }
}
